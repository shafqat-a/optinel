//! Reconnect, Duplicate and Split must make the same route decision as a
//! normal open. A session ticket belongs to one transport and its tools.
use super::*;
use connection_form::vpn;
use connection_form::credential;

pub(super) use connection_form::vpn::latest_connection;

pub(super) fn pending_ssh_notice(
    config: &terminal::terminal::SshTerminalConfig,
) -> Option<&'static str> {
    if let (Some(provider), None) = (config.pending_manager_login, config.pending_vpn_rule()) {
        return Some(match provider {
            "LastPass" => {
                "\r\n\x1b[36mPress Enter to approve LastPass and reconnect.\x1b[0m\r\n\r\n"
            }
            _ => "\r\n\x1b[36mPress Enter to approve 1Password and reconnect.\x1b[0m\r\n\r\n",
        });
    }
    Some(if config.pending_vpn_rule()?.required().is_some() {
        "\r\n\x1b[36mPress Enter to reconnect through the required VPN.\x1b[0m\r\n\r\n"
    } else {
        "\r\n\x1b[36mPress Enter to choose a VPN and reconnect.\x1b[0m\r\n\r\n"
    })
}

impl SshReconnectSource {
    pub(super) fn request_vpn(
        &self,
        window: &mut Window,
        cx: &mut App,
        open: impl Fn(Self, &mut Window, &mut App) -> bool + 'static,
    ) -> bool {
        let source = self.clone();
        credential::request_reopen(
            &self.connection,
            window,
            cx,
            Rc::new(move |ready, w, cx| {
                let mut next = source.clone();
                next.connection = ready;
                open(next, w, cx)
            }),
        )
    }
}

impl TerminalDuplicateSource {
    /// Returns true when an async picker (or a validation failure) owns this
    /// request. The synchronous constructor must then be skipped.
    pub(crate) fn request_vpn_copy(
        &self,
        window: &mut Window,
        cx: &mut App,
        open: impl Fn(Self, &mut Window, &mut App) -> bool + 'static,
    ) -> bool {
        let Self::Ssh { .. } = self else { return false };
        // Check even a system-routed tab in case sync added a VPN requirement.
        let source = match resolve_ssh_reconnect_source(self, |id| latest_connection(id, cx)) {
            Ok(Some(source)) => source,
            Ok(None) => return true,
            Err(e) => {
                window.push_notification(Notification::error(e.to_string()), cx);
                return true;
            }
        };
        source.request_vpn(window, cx, move |next, w, cx| {
            let connection = next.connection;
            open(
                Self::Ssh {
                    connection,
                    working_dir: next.working_dir,
                    sync_path_with_terminal: next.sync_path_with_terminal,
                },
                w,
                cx,
            )
        })
    }
}

impl TerminalView {
    pub(super) fn replace_route(&mut self, conn: &StoredConnection, cx: &mut Context<Self>) {
        let Ok(route) = conn.network_route() else {
            return;
        };
        if route.is_system() {
            return;
        }
        if let Some(TerminalDuplicateSource::Ssh { connection, .. }) = &self.duplicate_source {
            vpn::end_session_for(connection);
        }
        self.tab_route = Some(vpn::tab_route(route));
        self.ssh_tool_panels_pending = true;
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.update_vpn_connection(conn, cx));
        cx.emit(TabContentEvent::StateChanged);
        cx.notify();
    }
}
