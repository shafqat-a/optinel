//! Manage the opt-in password managers from the Keychain tab.
use super::{CredentialVaultView, vault_unlocked};
use gpui::{App, Context, Entity, WeakEntity, Window, div, prelude::*, px, rems};
use gpui_component::{
    ActiveTheme, Disableable, Sizable, WindowExt, Icon,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState},
    h_flex,
    notification::Notification,
    scroll::ScrollableElement,
    v_flex,
};
use one_assets::IconName;
use one_core::{
    connection_notifier::{ConnectionDataEvent, emit_connection_event},
    storage::{CredentialRepository, ManagerLink},
};
use optinel_passwords::{self as providers, Provider, Cancel, Link, Mode, Item, Vault};
use std::sync::Arc;

mod browser;
mod tasks;
mod view;

type Field = Entity<InputState>;

struct Panel {
    provider: Provider,
    parent: WeakEntity<CredentialVaultView>,
    repository: Arc<CredentialRepository>,
    original: Option<ManagerLink>,
    name: Field,
    suggested_name: Option<String>,
    reference: Field,
    account: Field,
    search: Field,
    mode: Mode,
    page: Page,
    vaults: Vec<Vault>,
    items: Vec<Item>,
    pending: Option<Cancel>,
    problem: Option<String>,
    checked: bool,
    paused: bool,
    installed: bool,
}

#[derive(Clone, Copy)]
enum Page {
    Editor,
    Vaults,
    Items(usize),
    LastPassItems,
}

impl CredentialVaultView {
    pub(super) fn open_password_manager(
        &mut self,
        (provider, id): (Provider, Option<i64>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !vault_unlocked() {
            let parent = cx.weak_entity();
            app_kit::vault::unlock::show_master_key_dialog_then(window, cx, move |w, cx| {
                if vault_unlocked() {
                    _ = parent.update(cx, |s, cx| {
                        s.reload(cx);
                        s.open_password_manager((provider, id), w, cx);
                    });
                }
            });
            return;
        }
        let settings = self.repository().and_then(|repo| {
            let paused = repo.manager_paused(provider).map_err(|e| e.to_string())?;
            let link = id
                .map(|id| {
                    repo.manager_link(id)
                        .map_err(|e| e.to_string())?
                        .filter(|l| l.link.provider() == provider)
                        .ok_or_else(|| "The selected link is no longer available.".to_string())
                })
                .transpose()?;
            Ok((repo, paused, link))
        });
        let (repository, paused, original) = match settings {
            Ok(s) => s,
            Err(message) => {
                window.push_notification(Notification::error(message), cx);
                return;
            }
        };
        let parent = cx.weak_entity();
        let panel =
            cx.new(|cx| Panel::new((parent, repository, provider, paused, original), window, cx));
        window.open_dialog(cx, move |dialog, window, _| {
            dialog
                .title(provider.name())
                .w(window.rem_size() * 36.0)
                .overlay_closable(false)
                // The search input handles Return. Do not dismiss the editor with it.
                .on_ok(|_, _, _| false)
                .child(panel.clone())
        });
    }
}

fn input(value: &str, hint: &str, window: &mut Window, cx: &mut App) -> Field {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(hint.to_owned())
            .default_value(value.to_owned())
    })
}

impl Panel {
    fn new(
        (parent, repository, provider, paused, original): (
            WeakEntity<CredentialVaultView>,
            Arc<CredentialRepository>,
            Provider,
            bool,
            Option<ManagerLink>,
        ),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let defaults = original.as_ref();
        let name = input(
            defaults.map_or("", |s| s.name.as_str()),
            "e.g. Work server",
            window,
            cx,
        );
        let reference = input(
            defaults.map_or("", |s| s.link.reference()),
            match provider {
                Provider::OnePassword => "op://vault/item/password",
                Provider::LastPass => "Numeric ID or choose Browse",
            },
            window,
            cx,
        );
        let account = input(
            defaults.map_or("", |s| s.link.account()),
            match provider {
                Provider::OnePassword => "Sign-in address or ID",
                Provider::LastPass => "Email or use Browse",
            },
            window,
            cx,
        );
        let search = input("", "Search by name or ID", window, cx);
        let mode = defaults.map_or(Mode::Login, |s| s.link.mode());
        for field in [&name, &reference, &account] {
            cx.subscribe(field, |s, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    s.checked = false;
                    s.problem = None;
                    cx.notify();
                }
            })
            .detach();
        }
        cx.subscribe_in(
            &search,
            window,
            |s, _, event: &InputEvent, w, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => s.pick_first(w, cx),
                _ => {}
            },
        )
        .detach();
        Self {
            parent,
            repository,
            provider,
            original,
            name,
            suggested_name: None,
            reference,
            account,
            search,
            mode,
            page: Page::Editor,
            vaults: Vec::new(),
            items: Vec::new(),
            pending: None,
            problem: None,
            checked: false,
            paused,
            installed: providers::installed(provider),
        }
    }

    fn link(&self, cx: &App) -> Result<Link, providers::Error> {
        self.provider.link(
            self.account.read(cx).value().trim(),
            self.reference.read(cx).value().trim(),
            self.mode,
        )
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        match self.repository.pause_manager(self.provider, !self.paused) {
            Ok(()) => {
                self.paused = !self.paused;
                self.vaults.clear();
                self.items.clear();
                self.page = Page::Editor;
                self.problem = None;
                self.checked = false;
            }
            Err(error) => self.problem = Some(error.to_string()),
        }
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        let before = self.original.as_ref().map(|s| s.id);
        let result = (|| -> anyhow::Result<i64> {
            self.repository.ensure_manager_available(self.provider)?;
            if let Some(original) = self.original.as_ref() {
                self.repository.check_manager_link(original)?;
            }
            let link = self.link(cx)?;
            self.repository
                .save_manager_link(before, &self.name.read(cx).value(), &link)
        })();
        let credential_id = match result {
            Ok(id) => id,
            Err(error) => {
                self.problem = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let event = if before.is_some() {
            ConnectionDataEvent::CredentialUpdated { credential_id }
        } else {
            ConnectionDataEvent::CredentialCreated { credential_id }
        };
        emit_connection_event(event, cx);
        let _ = self.parent.update(cx, |view, cx| view.reload(cx));
        window.close_dialog(cx);
        window.push_notification(
            Notification::success(format!("{} link saved in Keychain.", self.provider.name()))
                .autohide(true),
            cx,
        );
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(cancel) = self.pending.take() {
            cancel.cancel();
        }
    }
}
