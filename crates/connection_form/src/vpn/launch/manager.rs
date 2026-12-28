use super::*;
use gpui_component::dialog::DialogButtonProps;
use one_core::storage::ManagerLink;
use optinel_passwords::{Cancel, Mode};
use std::sync::Arc;

#[derive(Clone)]
struct Approval {
    profile: Profile,
    repository: Arc<CredentialRepository>,
    primary: Option<ManagerLink>,
    secondary: Option<ManagerLink>,
}

impl Approval {
    fn links(&self) -> impl Iterator<Item = &ManagerLink> {
        self.primary.iter().chain(self.secondary.iter())
    }

    fn prepare(profile: &Profile, cx: &App) -> Result<Option<Self>> {
        if profile.auth != Auth::Keychain {
            return Ok(None);
        }
        let repository = cx
            .try_global::<GlobalStorageState>()
            .and_then(|s| s.storage.get::<CredentialRepository>())
            .ok_or_else(|| anyhow::anyhow!("Keychain is unavailable."))?;
        let link = |id: Option<i64>, label: Option<&str>| {
            id.filter(|_| label.is_some())
                .map(|id| repository.manager_link(id))
                .transpose()
                .map(Option::flatten)
        };
        let primary = link(profile.credential, profile.primary_label())?;
        let secondary = link(profile.secondary, profile.secondary_label())?;
        if primary.is_none() && secondary.is_none() {
            return Ok(None);
        }
        let plan = Self {
            profile: profile.clone(),
            repository,
            primary,
            secondary,
        };
        plan.validate()?;
        Ok(Some(plan))
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            manager().snapshot().find(self.profile.id) == Some(&self.profile),
            "The VPN changed. Select the profile again."
        );
        ensure!(
            optinel_passwords::valid_label(&self.profile.name)
                && (self.profile.gateway.is_empty()
                    || optinel_passwords::valid_label(&self.profile.gateway)),
            "Check the VPN name and gateway before requesting a password."
        );
        for link in self.links() {
            ensure!(
                link.link.mode() != Mode::SshKey,
                "Choose a password for this VPN."
            );
            self.repository.check_manager_link(link)?;
        }
        Ok(())
    }

    fn action(&self) -> &'static str {
        let mut links = self.links().map(|link| link.link.provider());
        match (links.next(), links.next()) {
            (Some(primary), Some(secondary)) if primary != secondary => "Use both providers",
            (Some(provider), _) => provider.action(),
            _ => "Connect",
        }
    }

    fn prompt(&self) -> String {
        let fields = [
            (self.profile.primary_label(), &self.primary),
            (self.profile.secondary_label(), &self.secondary),
        ]
        .into_iter()
        .filter_map(|(label, link)| {
            let selected = link.as_ref()?;
            Some(format!(
                "{} from “{}” · {}",
                label?,
                selected.name,
                selected.link.provider().name()
            ))
        })
        .collect::<Vec<_>>()
        .join("\n");
        let host = if self.profile.gateway.is_empty() {
            self.profile.name.clone()
        } else {
            format!("{} ({})", self.profile.name, self.profile.gateway)
        };
        format!("Connect to {host} using these fields?\n\n{fields}")
    }

    fn fill(&self, mut secrets: Secrets, cancel: Cancel) -> Result<Secrets> {
        for (link, slot) in [
            (&self.primary, &mut secrets.primary),
            (&self.secondary, &mut secrets.secondary),
        ] {
            if let Some(link) = link {
                let result = optinel_passwords::password(&link.link, &cancel)?;
                *slot = result.secret.as_str().to_owned();
            }
        }
        Ok(secrets)
    }
}

impl Launch {
    pub(super) fn approve_external_login(
        &self,
        profile: &Profile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<bool> {
        let Some(plan) = Approval::prepare(profile, cx)? else {
            return Ok(false);
        };
        let owner = cx.weak_entity();
        window.open_dialog(cx, move |dialog, _, _| {
            let owner = owner.clone();
            let plan = plan.clone();
            dialog
                .title(format!("{} for this VPN?", plan.action()))
                .child(plan.prompt())
                .confirm()
                .button_props(
                    DialogButtonProps::default()
                        .ok_text(plan.action())
                        .cancel_text("Cancel")
                        .show_cancel(true),
                )
                .on_ok(move |_, w, cx| {
                    let _ = owner.update(cx, |s, cx| {
                        if let Err(error) = s.fetch(plan.clone(), w, cx) {
                            s.problem = Some(error.to_string());
                        }
                        cx.notify();
                    });
                    true
                })
        });
        Ok(true)
    }

    fn fetch(&mut self, plan: Approval, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.selected == Some(plan.profile.id) && !self.pending,
            "Choose the VPN again."
        );
        plan.validate()?;
        let p = &plan.profile;
        let mut secrets = Secrets::default();
        if plan.primary.is_none() {
            secrets.primary = Self::secret(&self.primary, p.credential, p.primary_label(), cx)?;
        }
        if plan.secondary.is_none() {
            secrets.secondary =
                Self::secret(&self.secondary, p.secondary, p.secondary_label(), cx)?;
        }
        let cancel = Cancel::default();
        self.external_login = Some(cancel.clone());
        self.pending = true;
        cx.spawn_in(window, async move |this, cx| {
            let work = plan.clone();
            let result = cx
                .background_executor()
                .spawn(async move { work.fill(secrets, cancel) })
                .await;
            let _ = this.update_in(cx, |s, _, cx| {
                let Some(job) = s.external_login.take() else {
                    return;
                };
                if job.cancelled() {
                    return;
                }
                let connected = result.and_then(|secrets| {
                    plan.validate()?;
                    manager().connect_selected(&plan.profile, secrets)
                });
                if let Err(error) = connected {
                    s.problem = Some(error.to_string());
                    s.pending = false;
                }
                cx.notify();
            });
        })
        .detach();
        Ok(())
    }
}

impl Drop for Launch {
    fn drop(&mut self) {
        if let Some(job) = self.external_login.take() {
            job.cancel();
        }
    }
}
