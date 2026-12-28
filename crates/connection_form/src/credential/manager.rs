//! Interactive authorization only. Background resolution, imports and restore
//! never invoke the provider. Access is consumed by exactly one foreground open.
use crate::vpn;
use anyhow::{Result, anyhow, ensure};
use gpui::{App, Context, Window, div, prelude::*};
use gpui_component::{
    ActiveTheme, Disableable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    notification::Notification,
    v_flex,
};
use one_core::storage::{
    ConnectionType, CredentialReference, CredentialRepository, GlobalStorageState, ManagerLink,
    StoredConnection,
};
use optinel_passwords::{Cancel, Mode};
use std::sync::Arc;

mod target;
use target::{Destination, validate};

type Resume = Box<dyn FnOnce(StoredConnection, &mut Window, &mut App) -> bool>;

struct Approval {
    destination: Destination,
    connection: StoredConnection,
    repo: Arc<CredentialRepository>,
    selected: ManagerLink,
    resume: Option<Resume>,
    pending: Option<Cancel>,
    problem: Option<String>,
}

impl Drop for Approval {
    fn drop(&mut self) {
        if let Some(cancel) = self.pending.take() {
            cancel.cancel();
        }
        if self.resume.is_some() {
            vpn::end_session_for(&self.connection);
        }
    }
}

pub fn uses_password_manager(connection: &StoredConnection) -> bool {
    Destination::from_connection(connection).is_some()
}

/// A true return means this action belongs to the dialog (or was denied).
pub fn approve_manager_login(
    connection: &StoredConnection,
    window: &mut Window,
    cx: &mut App,
    resume: impl FnOnce(StoredConnection, &mut Window, &mut App) -> bool + 'static,
) -> bool {
    let Some(destination) = Destination::from_connection(connection) else {
        return false;
    };
    let selected = prepare(connection, &destination, cx);
    let (repo, selected) = match selected {
        Ok(selected) => selected,
        Err(error) => {
            vpn::end_session_for(connection);
            window.push_notification(Notification::error(error.to_string()), cx);
            return true;
        }
    };
    let action = selected.link.provider().action();
    let view = cx.new(|_| Approval {
        destination,
        connection: connection.clone(),
        repo,
        selected,
        resume: Some(Box::new(resume)),
        pending: None,
        problem: None,
    });
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .title(action)
            .w(window.rem_size() * 29.0)
            .overlay_closable(false)
            .on_ok(|_, _, _| false)
            .child(view.clone())
    });
    true
}

fn prepare(
    connection: &StoredConnection,
    destination: &Destination,
    cx: &App,
) -> Result<(Arc<CredentialRepository>, ManagerLink)> {
    validate(connection, destination, cx)?;
    let repo = cx
        .try_global::<GlobalStorageState>()
        .and_then(|s| s.storage.get::<CredentialRepository>())
        .ok_or_else(|| anyhow!("Keychain is unavailable."))?;
    let selected = repo.authorize_manager_login(&destination.reference)?;
    ensure!(
        destination.protocol == "SSH" || selected.link.mode() != Mode::SshKey,
        "Choose a password for this desktop."
    );
    Ok((repo, selected))
}

impl Approval {
    fn check(&self, cx: &App) -> Result<()> {
        validate(&self.connection, &self.destination, cx)?;
        self.repo.check_manager_link(&self.selected)
    }

    fn proceed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.resume.is_none() || self.pending.is_some() {
            return;
        }
        if let Err(error) = self.check(cx) {
            self.problem = Some(error.to_string());
            cx.notify();
            return;
        }
        let selected = self.selected.clone();
        let cancel = Cancel::default();
        self.pending = Some(cancel.clone());
        self.problem = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { selected.sign_in(&cancel) })
                .await;
            let _ = this.update_in(cx, |s, window, cx| {
                if s.pending.take().is_none() {
                    return;
                }
                let connection = result.and_then(|access| {
                    s.check(cx)?;
                    s.repo.resolve_managed(&s.connection, access)
                });
                match connection {
                    Ok(connection) => s.finish(connection, window, cx),
                    Err(error) => {
                        s.problem = Some(error.to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn finish(
        &mut self,
        connection: StoredConnection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(resume) = self.resume.take() else {
            return;
        };
        let route = connection.network_route().ok();
        window.close_dialog(cx);
        window.defer(cx, move |w, cx| {
            if !resume(connection, w, cx)
                && let Some(route) = route
            {
                vpn::end_route(route);
            }
        });
    }
}

impl Render for Approval {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pending = self.pending.is_some();
        let action = match self.selected.link.mode() {
            Mode::Login => "username and password",
            Mode::Password => "password",
            Mode::SshKey => "private key",
        };
        let t = &self.destination;
        let network = self
            .connection
            .network_route()
            .ok()
            .and_then(|r| r.context())
            .and_then(|id| {
                vpn::manager()
                    .snapshot()
                    .find(id)
                    .map(|p| format!("VPN  ·  {}", p.name))
            });
        let theme = cx.theme();
        v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(format!(
                        "Use the {action} from this Keychain link for one connection?"
                    )),
            )
            .child(
                v_flex()
                    .gap_1()
                    .p_3()
                    .rounded_lg()
                    .bg(theme.muted)
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(self.selected.name.clone()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .child(format!("{}  ·  {}", t.protocol, t.endpoint())),
                    )
                    .when_some(network, |panel, via| {
                        panel.child(div().text_sm().child(via))
                    })
                    .children(t.via.iter().map(|via| div().text_sm().child(via.clone()))),
            )
            .when(pending, |v| {
                v.child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(self.selected.link.provider().waiting_message()),
                )
            })
            .when_some(self.problem.clone(), |v, error| {
                v.child(div().text_sm().text_color(theme.danger).child(error))
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-manager-login")
                            .label("Cancel")
                            .ghost()
                            .on_click(cx.listener(|s, _, w, cx| {
                                if let Some(c) = s.pending.take() {
                                    c.cancel();
                                }
                                w.close_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("approve-manager-login")
                            .primary()
                            .label(if self.problem.is_some() {
                                "Try again"
                            } else {
                                self.selected.link.provider().action()
                            })
                            .disabled(pending)
                            .on_click(cx.listener(|s, _, w, cx| s.proceed(w, cx))),
                    ),
            )
    }
}
