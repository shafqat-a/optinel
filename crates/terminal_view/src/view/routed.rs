//! Reconnect, Duplicate and Split must make the same route decision as a
//! normal open. A session ticket belongs to one transport and its tools.
use super::*;
use connection_form::vpn;
use one_core::storage::NetworkRoute;

pub(super) fn latest_connection(id: i64, cx: &App) -> anyhow::Result<Option<StoredConnection>> {
    let storage = cx
        .try_global::<GlobalStorageState>()
        .ok_or_else(|| anyhow::anyhow!("Global storage is unavailable"))?;
    let repository = storage
        .storage
        .get::<ConnectionRepository>()
        .ok_or_else(|| anyhow::anyhow!("ConnectionRepository not found"))?;
    repository.get(id)
}

fn still_current(selected: &StoredConnection, cx: &App) -> anyhow::Result<()> {
    let route = selected.network_route()?;
    anyhow::ensure!(route.ticket().is_some(), "A new VPN session is required.");
    if let Some(id) = selected.id {
        let current = latest_connection(id, cx)?
            .ok_or_else(|| anyhow::anyhow!("The saved connection was removed."))?;
        route.for_reopen(current.network_route()?)?;
        anyhow::ensure!(
            current.vpn_target()? == selected.vpn_target()?,
            "The connection destination changed. Reopen the connection."
        );
    }
    Ok(())
}

impl SshReconnectSource {
    pub(super) fn request_vpn(
        &self,
        window: &mut Window,
        cx: &mut App,
        open: impl Fn(Self, &mut Window, &mut App) -> bool + 'static,
    ) -> bool {
        if matches!(self.connection.network_route(), Ok(NetworkRoute::System)) {
            return false;
        }
        let source = self.clone();
        let accept = Rc::new(
            move |selected: StoredConnection, w: &mut Window, cx: &mut App| {
                let mut next = source.clone();
                next.connection = selected;
                if let Err(e) = still_current(&next.connection, cx) {
                    w.push_notification(Notification::error(e.to_string()), cx);
                } else if open(next.clone(), w, cx) {
                    return;
                }
                // The owning tab may have been closed during sign-in.
                vpn::end_session_for(&next.connection);
            },
        );
        vpn::launch(&self.connection, accept, window, cx)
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
            let resolved =
                connection_form::credential::resolve_connection_for_runtime(next.connection, cx);
            let connection = match resolved {
                Ok(conn) => conn,
                Err(error) => {
                    w.push_notification(Notification::error(error), cx);
                    return false;
                }
            };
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
