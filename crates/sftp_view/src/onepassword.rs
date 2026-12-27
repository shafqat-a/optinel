//! A restored transfer tab must not dial with an empty login or reuse
//! credentials or a VPN ticket from a previous transport.
use super::{ConnectionState, SftpView, ssh_config};
use connection_form::{credential, vpn};
use gpui::{Context, Window};
use one_core::storage::StoredConnection;
use std::rc::Rc;

impl SftpView {
    pub(super) fn waiting_for_onepassword(&self) -> bool {
        self.stored_connection
            .to_ssh_params()
            .is_ok_and(|p| p.waiting_for_onepassword())
    }

    pub(super) fn request_reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !credential::uses_onepassword(&self.stored_connection) {
            return self.reconnect(cx);
        }
        let mut pending = self.stored_connection.clone();
        pending.params = pending.params_for_storage();
        let owner = cx.weak_entity();
        let generation = self.connection_generation.current();
        let resume = Rc::new(
            move |ready: StoredConnection, _: &mut Window, cx: &mut gpui::App| {
                owner
                    .update(cx, |view, cx| {
                        if view.close_state.is_closing()
                            || !view.is_current_connection_generation(generation)
                            || !matches!(
                                view.connection_state,
                                ConnectionState::Disconnected { .. }
                            )
                        {
                            return false;
                        }
                        view.resume_onepassword(ready, cx)
                    })
                    .unwrap_or(false)
            },
        );
        credential::request_reopen(&pending, window, cx, resume);
    }

    fn resume_onepassword(&mut self, ready: StoredConnection, cx: &mut Context<Self>) -> bool {
        let Ok(resolved) = ssh_config::resolve_ssh_connection(&ready) else {
            self.set_connection_error("Could not load the file transfer settings.".into(), cx);
            return false;
        };
        vpn::end_session_for(&self.stored_connection);
        self.sftp_config = resolved.config;
        self.stored_connection = ready;
        self.reconnect(cx);
        true
    }
}
