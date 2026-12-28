use super::*;
use anyhow::{Context as _, Result, ensure};
use gpui_component::dialog::DialogButtonProps;
use one_core::connection_notifier::{ConnectionDataEvent, get_notifier};

fn report(result: Result<()>, window: &mut Window, cx: &mut App) -> bool {
    if let Err(error) = result {
        window.push_notification(Notification::error(error.to_string()), cx);
    }
    // The notification sits below a modal. Dismiss the completed confirmation
    // even on failure so the error and next step remain visible.
    true
}

fn repository(cx: &App) -> Result<std::sync::Arc<ConnectionRepository>> {
    cx.try_global::<GlobalStorageState>()
        .and_then(|s| s.storage.get::<ConnectionRepository>())
        .context("Unlock the connection library first.")
}

fn dependencies(id: Uuid, cx: &App) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for connection in repository(cx)?.list()? {
        if connection.network_route()?.required() == Some(id) {
            names.push(connection.name);
        }
    }
    Ok(names)
}

impl VpnTab {
    pub(super) fn show_session(&self, ticket: Uuid, window: &mut Window, cx: &mut Context<Self>) {
        let tabs = self.tabs.clone();
        // Activating a tab deactivates this view. Finish handling the click first.
        window.defer(cx, move |window, cx| {
            let found = tabs.upgrade().is_some_and(|tabs| {
                tabs.update(cx, |tabs, cx| tabs.show_vpn_session(ticket, window, cx))
            });
            if !found {
                window.push_notification(
                    Notification::warning("This session no longer has a tab in this window."),
                    cx,
                );
            }
        });
    }

    pub(super) fn stop_vpn(&self, p: &Profile, window: &mut Window, cx: &mut Context<Self>) {
        let profile = p.clone();
        let activation = self.state.activations.get(&p.id).cloned();
        let starting = self.state.state(p.id) == Status::Starting;
        let title = if starting {
            format!("Cancel connection to {}?", p.name)
        } else {
            format!("Disconnect {}?", p.name)
        };
        let live = self.live(p.id);
        let mut details = if live.is_empty() {
            "No Optinel sessions are using this VPN.".to_string()
        } else {
            let names = live.iter().map(|s| s.name.as_str()).collect::<Vec<_>>();
            format!(
                "These sessions will stop until you reconnect.\n\n{}",
                names.join("\n")
            )
        };
        if p.external.is_some() {
            details.push_str("\n\nOther apps using this VPN will also lose access.");
        }
        window.open_dialog(cx, move |dialog, _, _| {
            let profile = profile.clone();
            let activation = activation.clone();
            dialog
                .title(title.clone())
                .child(
                    div()
                        .id("vpn-stop-details")
                        .max_h(rems(14.))
                        .overflow_y_scroll()
                        .child(details.clone()),
                )
                .confirm()
                .button_props(
                    DialogButtonProps::default()
                        .ok_text(if starting {
                            "Stop connecting"
                        } else {
                            "Disconnect"
                        })
                        .cancel_text(if starting {
                            "Keep connecting"
                        } else {
                            "Cancel"
                        })
                        .show_cancel(true),
                )
                .on_ok(move |_, window, cx| {
                    report(
                        manager().disconnect_selected(&profile, activation.clone()),
                        window,
                        cx,
                    )
                })
        });
    }

    pub(super) fn remove_vpn(&self, p: &Profile, window: &mut Window, cx: &mut Context<Self>) {
        let id = p.id;
        let names = match dependencies(id, cx) {
            Ok(names) => names,
            Err(error) => {
                window.push_notification(Notification::error(error.to_string()), cx);
                return;
            }
        };
        if !names.is_empty() {
            let title = format!("{} is required", p.name);
            let message = format!(
                "Change the network route for these connections before removing the VPN.\n\n{}",
                names.join("\n")
            );
            window.open_dialog(cx, move |dialog, _, _| {
                dialog
                    .title(title.clone())
                    .child(
                        div()
                            .id("vpn-dependencies")
                            .max_h(rems(14.))
                            .overflow_y_scroll()
                            .child(message.clone()),
                    )
                    .alert()
            });
            return;
        }
        let title = format!("Remove {}?", p.name);
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title(title.clone())
                .child("This removes the local VPN profile. Original files and Keychain entries are kept.")
                .confirm().on_ok(move |_, window, cx| {
                    let result = dependencies(id, cx).and_then(|names| manager().remove(id, &names));
                    report(result, window, cx)
                })
        });
    }

    pub(super) fn rule(
        &self,
        conn: &StoredConnection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let route = conn
            .network_route()
            .unwrap_or(Route::Require(Uuid::nil()))
            .saved();
        let field = vpn::RouteField::for_rule(route, window, cx);
        let name = conn.name.clone();
        let id = conn.id.unwrap_or_default();
        let active = vpn::has_sessions(id, cx);
        let tab = cx.weak_entity();
        window.open_dialog(cx, move |dialog, window, _| {
            let tab = tab.clone();
            let field = field.clone();
            let help = if active {
                "Changing this route will close all tabs for this connection. Reconnect to use the new route."
            } else {
                "Choose a required VPN or decide which VPN to use each time you connect."
            };
            dialog.title("Network route")
                .w(window.rem_size() * 34.)
                .child(v_flex().gap_3().child(name.clone()).child(field.clone()).child(div().text_sm().child(help)))
                .confirm()
                .on_ok(move |_, window, cx| {
                    let next = field.read(cx).value(cx);
                    if next == route { return true; }
                    let tab = tab.clone();
                    let apply = move |w: &mut Window, cx: &mut App| {
                        let result = tab.update(cx, |s, cx| s.change_route(id, route, next, cx)).and_then(|r| r);
                        report(result, w, cx);
                    };
                    if active {
                        vpn::end_sessions(id, std::rc::Rc::new(apply), window, cx);
                    } else {
                        apply(window, cx);
                    }
                    true
                })
        });
    }

    fn change_route(&self, id: i64, old: Route, next: Route, cx: &mut Context<Self>) -> Result<()> {
        ensure!(
            self.home
                .upgrade()
                .is_some_and(|h| h.read(cx).can_manage_connection(id)),
            "You cannot change this saved route."
        );
        ensure!(
            !one_core::crypto::has_repo_password_set() || one_core::crypto::has_master_key(),
            "Unlock the connection library before changing a route."
        );
        let repo = repository(cx)?;
        let current = repo.get(id)?.context("Connection removed.")?;
        ensure!(
            current.network_route()?.saved() == old,
            "The saved route changed. Reopen the connection."
        );
        let live = optinel_vpn::sessions()
            .into_iter()
            .filter(|s| s.connection == Some(id))
            .collect::<Vec<_>>();
        ensure!(
            !vpn::has_sessions(id, cx),
            "A session started. Check the route change again."
        );
        if let Route::Require(vpn) = next {
            ensure!(
                manager().snapshot().find(vpn).is_some(),
                "Choose an existing VPN."
            );
        }
        let updated = current.with_network_route(next)?;
        for s in live {
            optinel_vpn::stop_session(s.ticket);
        }
        repo.update(&updated)?;
        if let Some(notifier) = get_notifier(cx) {
            let connection = repo.get(id)?.unwrap_or(updated);
            notifier.update(cx, |_, cx| {
                cx.emit(ConnectionDataEvent::ConnectionUpdated { connection })
            });
        }
        cx.notify();
        Ok(())
    }
}
