//! Change saved routes only after the affected tabs have agreed to close.
//! A live tab may reconnect using its original settings, even if disconnected.
use super::*;
use gpui_component::notification::Notification;
use one_core::tab_container::{GlobalTabContainer, TabContainer};

pub type AfterClose = Rc<dyn Fn(&mut Window, &mut App)>;

pub fn matches_tab(tab: &str, id: i64) -> bool {
    tab == format!("rdp-{id}")
        || ["ssh-terminal-", "sftp-", "rdp-"]
            .iter()
            .any(|prefix| tab.starts_with(&format!("{prefix}{id}-")))
}

fn tabs_for(id: i64, cx: &App) -> Vec<(Entity<TabContainer>, SharedString)> {
    let Some(container) = cx.try_global::<GlobalTabContainer>() else {
        return vec![];
    };
    let pane = container.primary_pane();
    pane.read(cx)
        .tabs()
        .iter()
        .filter(|tab| matches_tab(&tab.id(), id))
        .map(|tab| (pane.clone(), tab.id()))
        .collect()
}

pub fn has_sessions(id: i64, cx: &App) -> bool {
    !tabs_for(id, cx).is_empty()
        || optinel_vpn::sessions().iter().any(|session| {
            session.connection == Some(id)
                && matches!(
                    session.state,
                    optinel_vpn::State::Starting | optinel_vpn::State::Connected
                )
        })
}

pub fn end_sessions(id: i64, done: AfterClose, window: &mut Window, cx: &mut App) {
    let tabs = tabs_for(id, cx);
    let tickets = optinel_vpn::sessions()
        .into_iter()
        .filter(|s| s.connection == Some(id))
        .map(|s| s.ticket)
        .collect::<Vec<_>>();
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        for (pane, name) in tabs {
            let Ok(close) = cx.update_window(handle, |_, window, cx| {
                pane.update(cx, |tabs, cx| tabs.close_tab_by_id(&name, window, cx))
            }) else {
                return;
            };
            if !close.await {
                return;
            }
        }
        let _ = cx.update_window(handle, |_, window, cx| {
            for ticket in tickets {
                optinel_vpn::stop_session(ticket);
            }
            if has_sessions(id, cx) {
                window.push_notification(
                    Notification::warning("A new session opened. Check the route again."),
                    cx,
                );
                return;
            }
            done(window, cx);
        });
    })
    .detach();
}

impl RouteField {
    /// Called after validating the fields, before persisting changes. A retry
    /// goes through the form's normal validation and permission checks again.
    pub fn confirm_change(
        field: &Entity<Self>,
        editing: Option<i64>,
        retry: AfterClose,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let Some(id) = editing else { return false };
        let state = field.read(cx);
        if state.original == state.value(cx) || !has_sessions(id, cx) {
            return false;
        }
        window.open_dialog(cx, move |dialog, _, _| {
            let retry = retry.clone();
            dialog.title("Change the network route?")
                .child("Saving will close the open tabs for this connection. Reconnect to use the new route.")
                .confirm()
                .on_ok(move |_, window, cx| {
                    end_sessions(id, retry.clone(), window, cx);
                    true
                })
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_changes_only_match_the_complete_id() {
        for tab in ["rdp-7", "rdp-7-grant", "ssh-terminal-7-100", "sftp-7-900"] {
            assert!(matches_tab(tab, 7));
        }
        for tab in [
            "rdp-70",
            "ssh-terminal-70-11",
            "rdp-ephemeral-7-1",
            "local-7",
        ] {
            assert!(!matches_tab(tab, 7));
        }
    }
}
