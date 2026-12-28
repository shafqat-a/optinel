use super::*;
use anyhow::{Result, bail, ensure};
use gpui_component::notification::Notification;
use optinel_vpn::Secrets;
use std::time::Duration;

mod manager;
mod view;

pub fn connect_profile(profile: Profile, window: &mut Window, cx: &mut App) {
    if profile.external.is_some() {
        if let Err(error) = manager().connect_selected(&profile, Secrets::default()) {
            window.push_notification(Notification::error(error.to_string()), cx);
        }
        return;
    }
    show(None, Some(profile.id), window, cx);
}

/// Returns true if the request has been intercepted (including all failures).
pub fn launch(conn: &StoredConnection, open: Open, window: &mut Window, cx: &mut App) -> bool {
    let rule = match conn.network_route() {
        Ok(Route::System) => return false,
        Ok(route) => route.saved(),
        Err(_) => {
            window.push_notification(
                Notification::error(
                    "The network route is invalid. Edit this connection before opening it.",
                ),
                cx,
            );
            return true;
        }
    };
    show(Some((conn.clone(), open)), rule.required(), window, cx);
    true
}

fn show(
    target: Option<(StoredConnection, Open)>,
    selected: Option<Uuid>,
    window: &mut Window,
    cx: &mut App,
) {
    let title = if target.is_none() {
        "Connect VPN"
    } else if selected.is_some() {
        "VPN required"
    } else {
        "Choose a VPN"
    };
    let view = cx.new(|cx| Launch::new(target, selected, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .title(title)
            .w(window.rem_size() * 34.0)
            .overlay_closable(false)
            .child(view.clone())
    });
}

struct Launch {
    target: Option<(StoredConnection, Open)>,
    fixed: bool,
    selected: Option<Uuid>,
    primary: Text,
    secondary: Text,
    problem: Option<String>,
    pending: bool,
    external_login: Option<optinel_passwords::Cancel>,
    automatic: bool,
    current: Snapshot,
}

impl Launch {
    fn new(
        target: Option<(StoredConnection, Open)>,
        selected: Option<Uuid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fixed = selected.is_some();
        manager().request_refresh();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if this.update_in(cx, |s, w, cx| s.poll(w, cx)).unwrap_or(true) {
                    break;
                }
            }
        })
        .detach();
        Self {
            fixed,
            selected,
            target,
            primary: input("", "Required", true, window, cx),
            secondary: input("", "Required", true, window, cx),
            problem: None,
            pending: false,
            external_login: None,
            automatic: fixed,
            current: manager().snapshot(),
        }
    }

    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let state = manager().snapshot();
        if state != self.current {
            self.current = state;
            cx.notify();
        }
        if self.external_login.is_some()
            || !self.current.ready
            || (!self.pending && !self.automatic)
        {
            return false;
        }
        let Some(id) = self.selected else {
            return false;
        };
        match self.current.state(id) {
            Status::Connected(tunnel) => {
                self.automatic = false;
                self.pending = false;
                if let Err(e) = self.finish(tunnel, window, cx) {
                    self.problem = Some(e.to_string());
                    cx.notify();
                    return false;
                }
                return true;
            }
            Status::Starting | Status::Checking => {}
            state => {
                if self.pending {
                    self.problem = Some(
                        state
                            .reason()
                            .unwrap_or("The VPN did not connect. Please retry.")
                            .into(),
                    );
                    self.pending = false;
                    cx.notify();
                }
                self.automatic = false;
            }
        }
        false
    }

    fn finish(
        &self,
        tunnel: optinel_vpn::Tunnel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        tunnel.verify()?;
        if let Some((connection, open)) = &self.target {
            let (host, port) = connection.vpn_target()?;
            let route = manager().authorize(
                connection.network_route()?.saved(),
                &tunnel,
                connection.id,
                &connection.name,
                &host,
                port,
            )?;
            let routed = connection.with_network_route(route)?;
            let open = open.clone();
            window.close_dialog(cx);
            window.defer(cx, move |window, cx| open(routed, window, cx));
        } else {
            window.close_dialog(cx);
        }
        Ok(())
    }

    fn choose(&mut self, id: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(id);
        self.problem = None;
        self.automatic = false;
        for field in [&self.primary, &self.secondary] {
            field.update(cx, |state, cx| state.set_value("", window, cx));
        }
        cx.notify();
    }

    fn create(&self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        open_editor(
            None,
            Some(Rc::new(move |id, w, cx| {
                let _ = this.update(cx, |s, cx| {
                    s.current = manager().snapshot();
                    s.choose(id, w, cx);
                });
            })),
            window,
            cx,
        );
    }

    fn secret(
        field: &Text,
        reference: Option<i64>,
        label: Option<&str>,
        cx: &App,
    ) -> Result<String> {
        let Some(label) = label else {
            return Ok(String::new());
        };
        let secret = if let Some(id) = reference {
            let repo = cx
                .try_global::<GlobalStorageState>()
                .and_then(|s| s.storage.get::<CredentialRepository>())
                .ok_or_else(|| anyhow::anyhow!("Unlock Optinel’s Keychain to continue."))?;
            ensure!(
                one_core::crypto::has_master_key(),
                "Unlock Optinel’s Keychain to continue."
            );
            repo.get_plaintext(id)?
                .and_then(|c| c.password)
                .unwrap_or_default()
        } else {
            field.read(cx).value().to_string()
        };
        ensure!(
            !secret.is_empty(),
            "{} is required. Check the profile and Keychain entry.",
            label
        );
        Ok(secret)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Result<()> {
        self.problem = None;
        self.automatic = false;
        let Some(id) = self.selected else {
            bail!("Choose a VPN.")
        };
        let snap = manager().snapshot();
        let Some(profile) = snap.find(id) else {
            bail!("VPN missing. Edit the saved route to re-link it.")
        };
        if let Some((target, _)) = &self.target {
            target.vpn_target()?;
        }
        match snap.state(id) {
            Status::Connected(tunnel) => return self.finish(tunnel, window, cx),
            Status::Starting => {}
            Status::Offline | Status::Failed(_) => {
                if self.approve_external_login(profile, window, cx)? {
                    return Ok(());
                }
                let mut secrets = Secrets::default();
                secrets.primary = Self::secret(
                    &self.primary,
                    profile.credential,
                    profile.primary_label(),
                    cx,
                )?;
                secrets.secondary = Self::secret(
                    &self.secondary,
                    profile.secondary,
                    profile.secondary_label(),
                    cx,
                )?;
                manager().connect_selected(profile, secrets)?;
                for input in [&self.primary, &self.secondary] {
                    input.update(cx, |state, cx| state.set_value("", window, cx));
                }
            }
            other => bail!(
                "{}",
                other
                    .reason()
                    .unwrap_or("Wait for the provider check to finish.")
            ),
        }
        self.pending = true;
        self.current = manager().snapshot();
        Ok(())
    }
}
