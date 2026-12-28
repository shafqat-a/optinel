//! Network profiles and saved SSH/RDP routes in a normal workspace tab.
use connection_form::vpn::{self, manager};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, SharedString, WeakEntity,
    Window, div, prelude::*, px, rems,
};
use gpui_component::{
    ActiveTheme, Disableable, Icon, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    notification::Notification,
    v_flex,
};
use one_assets::IconName;
use one_core::{
    storage::{
        ConnectionRepository, ConnectionType, GlobalStorageState, StoredConnection,
        traits::Repository,
    },
    tab_container::{TabConnectionStatus, TabContainer, TabContent, TabContentEvent},
};
use one_ui::fonts::InterfaceText;
use optinel_vpn::{Profile, Route, Session, Snapshot, State, Status, Uuid};
use std::time::Duration;

use crate::home_tab::HomePage;

mod actions;
mod control;
mod rows;

pub(crate) struct VpnTab {
    focus: FocusHandle,
    home: WeakEntity<HomePage>,
    tabs: WeakEntity<TabContainer>,
    state: Snapshot,
    sessions: Vec<Session>,
    visible: bool,
}

impl VpnTab {
    pub(crate) fn new(
        home: WeakEntity<HomePage>,
        tabs: WeakEntity<TabContainer>,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Some(page) = home.upgrade() {
            cx.observe(&page, |_, _, cx| cx.notify()).detach();
        }
        manager().request_refresh();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(650))
                    .await;
                if this
                    .update(cx, |s, cx| {
                        if s.visible {
                            s.refresh(cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            home,
            tabs,
            focus: cx.focus_handle(),
            state: manager().snapshot(),
            sessions: optinel_vpn::sessions(),
            visible: true,
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let new = manager().snapshot();
        let sessions = optinel_vpn::sessions();
        if new != self.state
            || sessions
                .iter()
                .map(|s| (s.ticket, &s.state))
                .ne(self.sessions.iter().map(|s| (s.ticket, &s.state)))
        {
            self.state = new;
            self.sessions = sessions;
            cx.notify();
        }
    }

    fn connections(&self, cx: &App) -> Vec<StoredConnection> {
        self.home
            .upgrade()
            .map(|h| {
                h.read(cx)
                    .connections
                    .iter()
                    .filter(|c| {
                        matches!(
                            c.connection_type,
                            ConnectionType::SshSftp | ConnectionType::Rdp
                        ) && c.id.is_some()
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn live(&self, id: Uuid) -> Vec<&Session> {
        self.sessions
            .iter()
            .filter(|s| s.profile == id && running(s))
            .collect()
    }

    fn system_open(&self, id: i64, cx: &App) -> bool {
        self.tabs.upgrade().is_some_and(|tabs| {
            tabs.read(cx).tabs().iter().any(|tab| {
                vpn::matches_tab(&tab.id(), id)
                    && tab.content().connection_status(cx)
                        != Some(TabConnectionStatus::Disconnected)
            })
        })
    }
}

// One saved entry may be open via several VPNs. Each end/reconnect
// control must refer to exactly the transport on the same row.
fn session_rows(sessions: &[Session], id: Option<i64>) -> Vec<Option<Session>> {
    let mut rows: Vec<_> = sessions
        .iter()
        .filter(|s| s.connection == id && (running(s) || matches!(s.state, State::Blocked(_))))
        .cloned()
        .map(Some)
        .collect();
    if rows.is_empty() {
        rows.push(None);
    }
    rows
}

fn running(session: &Session) -> bool {
    matches!(session.state, State::Starting | State::Connected)
}

impl EventEmitter<TabContentEvent> for VpnTab {}
impl Focusable for VpnTab {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl TabContent for VpnTab {
    fn content_key(&self) -> &'static str {
        "Vpns"
    }
    fn title(&self, _: &App) -> SharedString {
        "VPNs".into()
    }
    fn icon(&self, _: &App) -> Option<Icon> {
        Some(IconName::VpnShield.into())
    }
    fn on_activate(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.visible = true;
        self.refresh(cx);
        manager().request_refresh();
    }
    fn on_deactivate(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.visible = false;
    }
}

impl Render for VpnTab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let bg = theme.background;
        let online = self
            .state
            .status
            .values()
            .filter(|s| matches!(s, Status::Connected(_)))
            .count();
        let total = self.state.profiles.len();
        let summary = if total == 0 {
            "Private routes for SSH, Remote Desktop and MikroTik".to_string()
        } else {
            format!("{online} connected  ·  {total} saved")
        };
        let profiles = self.state.profiles.clone();
        let remotes = self.connections(cx);
        let compact = window.viewport_size().width < window.rem_size() * 78.;
        let group = || {
            v_flex()
                .w_full()
                .rounded_lg()
                .border_1()
                .border_color(border)
                .bg(bg)
                .overflow_hidden()
        };
        let header = h_flex()
            .gap_2()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().page_title().child("VPN connections"))
                    .child(div().text_sm().text_color(muted).child(summary)),
            )
            .child(
                Button::new("vpn-refresh")
                    .ghost()
                    .icon(IconName::Refresh)
                    .tooltip("Refresh VPN status")
                    .on_click(|_, _, _| manager().request_refresh()),
            )
            .child(
                Button::new("vpn-add")
                    .primary()
                    .icon(IconName::Plus)
                    .label("New VPN")
                    .on_click(|_, w, cx| vpn::open_editor(None, None, w, cx)),
            );
        let mut body = v_flex().w_full().max_w(rems(76.)).gap_3().child(header);
        if let Some(reason) = self.state.error.clone() {
            body = body.child(div().text_sm().text_color(cx.theme().danger).child(reason));
        }
        let mut list = group();
        if profiles.is_empty() {
            list=list.child(self.empty(IconName::VpnShield,"No VPNs yet",
                "Import a WireGuard or OpenVPN file, define a VPN, or link one from NetworkManager.",cx));
        }
        for (i, profile) in profiles.into_iter().enumerate() {
            list = list.child(self.profile_row(profile, i, compact, cx));
        }
        body = body.child(list).child(
            h_flex()
                .mt_3()
                .gap_2()
                .justify_between()
                .child(div().section_title().child("Remote connections"))
                .child(
                    Button::new("vpn-add-connection")
                        .ghost()
                        .icon(IconName::Plus)
                        .label("Add SSH or RDP")
                        .on_click(|_, w, cx| {
                            app_kit::connection_actions::open_new_connection(w, cx)
                        }),
                ),
        );
        let mut remote_list = group();
        if remotes.is_empty() {
            remote_list = remote_list.child(self.empty(
                IconName::Monitor,
                "No saved SSH or RDP connections",
                "Add a connection to choose its network route.",
                cx,
            ));
        }
        let mut row_index = 0;
        for conn in remotes {
            let sessions = session_rows(&self.sessions, conn.id);
            for session in sessions {
                remote_list = remote_list.child(self.remote_row(
                    conn.clone(),
                    session,
                    row_index,
                    compact,
                    cx,
                ));
                row_index += 1;
            }
        }
        body = body.child(remote_list).child(
            h_flex()
                .gap_2()
                .text_sm()
                .text_color(muted)
                .child(IconName::VpnShield.mono().with_size(px(15.)))
                .child("Required VPNs never fall back to system routing."),
        );
        v_flex()
            .id("vpn-view")
            .track_focus(&self.focus)
            .size_full()
            .min_h_0()
            .bg(cx.theme().muted.opacity(0.35))
            .overflow_y_scroll()
            .child(div().w_full().flex().justify_center().p_5().child(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_routes_keep_independent_actions() {
        let session = |state| Session {
            connection: Some(12),
            profile: Uuid::new_v4(),
            name: "Lab".into(),
            ticket: Uuid::new_v4(),
            state,
        };
        let pair = [
            session(State::Connected),
            session(State::Blocked("Lost".into())),
        ];
        let visible = session_rows(&pair, Some(12));
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].as_ref().unwrap().ticket, pair[0].ticket);
        assert_eq!(visible[1].as_ref().unwrap().ticket, pair[1].ticket);
        assert!(session_rows(&pair, Some(19))[0].is_none());
    }
}
