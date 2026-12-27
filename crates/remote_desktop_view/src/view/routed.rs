//! A manual reconnect belongs to this tab but starts a new transport.
//! A restored tab only has its saved rule, never a reusable VPN ticket.
use super::{
    RemoteDesktopConnectionOptions, RemoteDesktopProtocol, RemoteDesktopView,
    RemoteDesktopViewConfig, TabContentEvent,
};
use anyhow::{Result, ensure};
use connection_form::{credential, vpn};
use gpui::{App, Context, Window};
use gpui_component::{WindowExt, notification::Notification};
use one_core::storage::{ConnectionType, NetworkRoute as Route, StoredConnection};
use std::rc::Rc;

pub(super) fn route(options: &RemoteDesktopConnectionOptions) -> Route {
    options
        .proxy
        .as_ref()
        .and_then(|p| p.proxy_type.vpn())
        .unwrap_or_default()
}

impl RemoteDesktopViewConfig {
    pub fn popup_title(&self) -> String {
        vpn::tab_route(route(&self.options)).window_title(&self.title)
    }

    /// Two VPNs can serve different desktops at the exact same IP and port.
    pub fn popup_key(&self) -> String {
        let key = format!("remote-desktop:{}", self.options.destination);
        match route(&self.options).ticket() {
            Some(ticket) => format!("{key}:{ticket}"),
            None => key,
        }
    }
}

pub(super) enum Source {
    // A saved connection is reread at reconnect, so the view does not keep
    // another copy of the resolved credentials or an obsolete saved rule.
    Saved(i64),
    Temporary(Box<StoredConnection>),
}

impl Source {
    pub(super) fn new(connection: StoredConnection) -> Self {
        match connection.id {
            Some(id) => Self::Saved(id),
            None => Self::Temporary(Box::new(connection)),
        }
    }

    fn reload(&self, cx: &App) -> Result<StoredConnection> {
        match self {
            Self::Saved(id) => vpn::latest_connection(*id, cx)?
                .ok_or_else(|| anyhow::anyhow!("The saved desktop was removed.")),
            Self::Temporary(conn) => Ok((**conn).clone()),
        }
    }
}

fn for_reopen(
    previous: &RemoteDesktopConnectionOptions,
    current: StoredConnection,
) -> Result<StoredConnection> {
    ensure!(
        current.connection_type == ConnectionType::Rdp,
        "The saved connection is no longer an RDP desktop."
    );
    let rule = route(previous).for_reopen(current.network_route()?)?;
    let params = current.to_remote_desktop_params()?;
    ensure!(
        previous.destination == format!("{}:{}", params.host, params.port),
        "The saved desktop address changed. Reopen the connection."
    );
    current.with_network_route(rule)
}

fn selected_options(
    previous: &RemoteDesktopConnectionOptions,
    selected: &StoredConnection,
    cx: &App,
) -> Result<RemoteDesktopConnectionOptions> {
    vpn::validate_selection(selected, cx)?;
    let ticket = selected.network_route()?;
    route(previous).for_reopen(ticket)?;
    let resolved = credential::resolve_connection_for_runtime(selected.clone(), cx)
        .map_err(anyhow::Error::msg)?;
    let options =
        RemoteDesktopConnectionOptions::from_storage_params(resolved.to_remote_desktop_params()?);
    ensure!(
        options.protocol == RemoteDesktopProtocol::Rdp
            && options.destination == previous.destination
            && route(&options) == ticket,
        "The desktop or its VPN route changed. Reopen the connection."
    );
    Ok(options)
}

impl RemoteDesktopView {
    pub(super) fn waiting_for_vpn(&self) -> bool {
        matches!(route(&self.options), Route::Ask | Route::Require(_))
    }

    /// Only an unchanged system route can reuse the existing backend.
    pub(super) fn request_vpn_reconnect(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let saved = self
            .reconnect_source
            .reload(cx)
            .and_then(|c| for_reopen(&self.options, c));
        let connection = match saved {
            Ok(connection) => connection,
            Err(error) => {
                window.push_notification(Notification::error(error.to_string()), cx);
                return true;
            }
        };
        let owner = cx.weak_entity();
        let previous = route(&self.options);
        let open = Rc::new(
            move |next: StoredConnection, window: &mut Window, cx: &mut App| {
                let result = owner.update(cx, |view, cx| {
                    ensure!(
                        !view.connected && route(&view.options) == previous,
                        "This desktop session has already changed."
                    );
                    let options = selected_options(&view.options, &next, cx)?;
                    view.replace_vpn_runtime(options, cx);
                    view.tab_route = vpn::tab_route(route(&view.options));
                    if view.tab_index.is_none() {
                        window.set_window_title(&view.tab_route.window_title(&view.title));
                    }
                    vpn::end_route(previous);
                    cx.emit(TabContentEvent::StateChanged);
                    cx.notify();
                    Ok::<(), anyhow::Error>(())
                });
                match result {
                    Ok(Ok(())) => return,
                    Ok(Err(error)) => {
                        window.push_notification(Notification::error(error.to_string()), cx)
                    }
                    Err(_) => {}
                }
                // Sign-in can finish after the window or tab has closed.
                vpn::end_session_for(&next);
            },
        );
        vpn::launch(&connection, open, window, cx)
    }
}

#[cfg(test)]
mod tests;
