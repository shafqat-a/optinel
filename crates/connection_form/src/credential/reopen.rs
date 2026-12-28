//! Interactive reconnects follow the same order as opening a new connection.
//! A saved VPN policy is resolved first and a linked login is always read afresh.
use super::{approve_manager_login, resolve_connection_for_runtime};
use crate::vpn;
use gpui::{App, Window};
use gpui_component::{WindowExt, notification::Notification};
use one_core::storage::StoredConnection;
use std::rc::Rc;

type Open = Rc<dyn Fn(StoredConnection, &mut Window, &mut App) -> bool>;

pub fn request_reopen(
    connection: &StoredConnection,
    window: &mut Window,
    cx: &mut App,
    open: Open,
) -> bool {
    if connection
        .network_route()
        .is_ok_and(|route| route.is_system())
    {
        return approve_manager_login(connection, window, cx, move |ready, w, cx| {
            open(ready, w, cx)
        });
    }
    let selected = Rc::new(
        move |next: StoredConnection, w: &mut Window, cx: &mut App| {
            if let Err(error) = vpn::validate_selection(&next, cx) {
                w.push_notification(Notification::error(error.to_string()), cx);
                vpn::end_session_for(&next);
                return;
            }
            let linked = open.clone();
            if approve_manager_login(&next, w, cx, move |ready, w, cx| linked(ready, w, cx)) {
                return;
            }
            let opened = match resolve_connection_for_runtime(next.clone(), cx) {
                Ok(ready) => open(ready, w, cx),
                Err(error) => {
                    w.push_notification(Notification::error(error), cx);
                    false
                }
            };
            if !opened {
                vpn::end_session_for(&next);
            }
        },
    );
    vpn::launch(connection, selected, window, cx)
}
