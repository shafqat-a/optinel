use super::*;

fn text(title: String, subtitle: String, cx: &App) -> gpui::Div {
    v_flex()
        .min_w_0()
        .flex_1()
        .child(
            div()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .truncate()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(subtitle),
        )
}

fn indicator(label: &str, color: Hsla) -> gpui::Div {
    h_flex()
        .gap_1p5()
        .text_sm()
        .text_color(color)
        .child(div().size(px(7.)).rounded_full().bg(color))
        .child(label.to_owned())
}

fn icon(icon: IconName, color: Hsla) -> gpui::Div {
    h_flex()
        .size(rems(2.3))
        .flex_shrink_0()
        .rounded_lg()
        .justify_center()
        .bg(color.opacity(0.12))
        .child(icon.mono().with_size(px(19.)).text_color(color))
}

fn row(i: usize, cx: &App) -> gpui::Div {
    v_flex()
        .gap_1()
        .px_3()
        .py_2()
        .when(i > 0, |el| el.border_t_1().border_color(cx.theme().border))
}

impl VpnTab {
    pub(super) fn empty(
        &self,
        glyph: IconName,
        label: &'static str,
        details: &'static str,
        cx: &App,
    ) -> gpui::Div {
        let color = cx.theme().primary;
        h_flex().gap_3().p_4().child(icon(glyph, color)).child(
            v_flex()
                .flex_1()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(details),
                ),
        )
    }

    pub(super) fn profile_row(
        &self,
        p: Profile,
        i: usize,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let count = self.live(p.id).len();
        let status = self.state.state(p.id);
        let color = match status {
            Status::Connected(_) => cx.theme().success,
            Status::Unusable(_) | Status::Failed(_) => cx.theme().danger,
            _ => cx.theme().muted_foreground,
        };
        let pending = matches!(status, Status::Starting | Status::Stopping);
        let managed = p.kind.managed();
        let linked = p.external.is_some();
        let waiting =
            linked && status == Status::Starting && !self.state.activations.contains_key(&p.id);
        let (label, enabled) = if waiting {
            ("Starting…", false)
        } else {
            control::button(&p, &status)
        };
        let subtitle = if linked && !compact {
            "System VPN".into()
        } else if linked {
            format!("{} · System VPN", p.kind.label())
        } else if compact {
            format!("{} · {}", p.kind.label(), p.gateway)
        } else {
            p.gateway.clone()
        };
        let id = p.id;
        let edit = p.clone();
        let delete = p.clone();
        let connected = status.busy();
        let info = if count == 1 {
            "1 session".to_string()
        } else {
            format!("{count} sessions")
        };
        let line = h_flex()
            .gap_2()
            .child(icon(
                IconName::VpnShield,
                if matches!(status, Status::Connected(_)) {
                    cx.theme().success
                } else {
                    cx.theme().primary
                },
            ))
            .child(text(p.name.clone(), subtitle, cx))
            .when(!compact, |el| {
                el.child(div().w(rems(9.)).text_sm().truncate().child(p.kind.label()))
            })
            .child(
                v_flex()
                    .w(rems(8.5))
                    .child(indicator(vpn::status_label(&status), color))
                    .when(count > 0, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(info),
                        )
                    }),
            )
            .child(
                Button::new(format!("vpn-switch-{id}"))
                    .label(label)
                    .small()
                    .w(rems(7.))
                    .disabled(!enabled)
                    .when(linked && !connected, |button| {
                        button.tooltip("Connect with NetworkManager using this VPN’s system routes")
                    })
                    .on_click(cx.listener(move |s, _, win, cx| {
                        if managed {
                            manager().request_refresh();
                        } else if connected {
                            s.stop_vpn(&p, win, cx)
                        } else {
                            vpn::connect_profile(p.clone(), win, cx);
                            s.refresh(cx);
                        }
                    })),
            )
            .child(
                Button::new(format!("vpn-edit-{id}"))
                    .ghost()
                    .small()
                    .icon(IconName::Edit)
                    .tooltip("Edit VPN")
                    .disabled(pending)
                    .on_click(move |_, w, cx| vpn::open_editor(Some(edit.clone()), None, w, cx)),
            )
            .child(
                Button::new(format!("vpn-remove-{id}"))
                    .small()
                    .ghost()
                    .icon(IconName::Delete)
                    .tooltip("Remove VPN")
                    .disabled(count > 0 || pending || (!linked && !managed && connected))
                    .on_click(cx.listener(move |s, _, w, cx| s.remove_vpn(&delete, w, cx))),
            );
        row(i, cx).child(line).when_some(
            status
                .reason()
                .filter(|reason| Some(*reason) != self.state.error.as_deref()),
            |el, msg| {
                el.child(
                    div()
                        .text_xs()
                        .pl_2()
                        .text_color(cx.theme().muted_foreground)
                        .child(msg.to_owned()),
                )
            },
        )
    }

    pub(super) fn remote_row(
        &self,
        conn: StoredConnection,
        session: Option<Session>,
        i: usize,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let id = conn.id.unwrap_or_default();
        let can_edit = self
            .home
            .upgrade()
            .is_some_and(|h| h.read(cx).can_manage_connection(id));
        let rule = conn
            .network_route()
            .unwrap_or(Route::Require(Uuid::nil()))
            .saved();
        let (glyph, description) = if conn.connection_type == ConnectionType::Rdp {
            (
                IconName::Monitor,
                conn.to_remote_desktop_params()
                    .map(|p| format!("RDP · {}", p.host))
                    .unwrap_or_default(),
            )
        } else {
            (
                IconName::SquareTerminal,
                conn.to_ssh_params()
                    .map(|p| format!("SSH · {}", p.host))
                    .unwrap_or_default(),
            )
        };
        let live = session.as_ref().filter(|s| running(s));
        let blocked = session
            .as_ref()
            .filter(|s| matches!(s.state, State::Blocked(_)));
        let missing = rule
            .required()
            .is_some_and(|v| self.state.find(v).is_none());
        let system = rule.is_system() && self.system_open(id, cx);
        let (state, color, detail) = if let Some(s) = live {
            let name = self
                .state
                .find(s.profile)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            (
                if s.state == State::Connected {
                    "Connected"
                } else {
                    "Connecting…"
                },
                cx.theme().success,
                format!("Via {name}"),
            )
        } else if system {
            ("Open", cx.theme().success, "System routing".into())
        } else if missing || blocked.is_some() {
            let name = blocked
                .and_then(|s| self.state.find(s.profile))
                .map(|p| format!("Via {}", p.name))
                .unwrap_or_default();
            ("Blocked", cx.theme().danger, name)
        } else {
            ("Closed", cx.theme().muted_foreground, String::new())
        };
        let route = conn.clone();
        let edit = conn.clone();
        let ticket = live.map(|s| s.ticket);
        let location = session.as_ref().and_then(|s| {
            self.tabs
                .upgrade()?
                .read(cx)
                .vpn_session_location(s.ticket, cx)
        });
        let description = match &location {
            Some(place) => format!("{description} · {place}"),
            None => description,
        };
        let show_session = session
            .as_ref()
            .filter(|_| location.is_some())
            .map(|s| s.ticket);
        let line = h_flex()
            .gap_2()
            .child(icon(glyph, cx.theme().primary))
            .child(text(conn.name.clone(), description, cx))
            .child(
                Button::new(("remote-vpn-rule", i))
                    .small()
                    .ghost()
                    .disabled(!can_edit)
                    .w(rems(if compact { 10. } else { 13. }))
                    .justify_start()
                    .icon(if rule.required().is_some() {
                        IconName::VpnShield
                    } else {
                        IconName::Network
                    })
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .child(vpn::route_label(rule, &self.state)),
                    )
                    .child(IconName::ChevronDown.mono().with_size(px(12.)))
                    .on_click(cx.listener(move |s, _, w, cx| s.rule(&route, w, cx))),
            )
            .child(v_flex().w(rems(8.5)).child(indicator(state, color)).when(
                !detail.is_empty(),
                |el| {
                    el.child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    )
                },
            ))
            .child(
                div()
                    .w(rems(1.75))
                    .flex_shrink_0()
                    .when_some(show_session, |el, token| {
                        el.child(
                            Button::new(("remote-vpn-show", i))
                                .small()
                                .ghost()
                                .icon(IconName::ExternalLink)
                                .tooltip("Show this session’s tab")
                                .accessibility_label("Show session tab")
                                .on_click(
                                    cx.listener(move |s, _, w, cx| s.show_session(token, w, cx)),
                                ),
                        )
                    }),
            )
            .child(
                Button::new(("remote-vpn-connect", i))
                    .small()
                    .w(rems(7.5))
                    .label(if ticket.is_some() || system {
                        "End session"
                    } else if blocked.is_some() {
                        "Reconnect"
                    } else {
                        "Connect"
                    })
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if let Some(token) = ticket {
                            optinel_vpn::stop_session(token);
                            s.refresh(cx);
                        } else if system {
                            vpn::end_sessions(id, std::rc::Rc::new(|_, _| {}), w, cx);
                        } else {
                            let _ = s.home.update(cx, |home, cx| {
                                home.open_connection_from_quick(&conn, w, cx)
                            });
                        }
                    })),
            )
            .child(
                Button::new(("remote-vpn-edit", i))
                    .small()
                    .ghost()
                    .disabled(!can_edit)
                    .icon(IconName::Edit)
                    .tooltip("Edit connection")
                    .on_click(cx.listener(move |s, _, w, cx| {
                        let _ = s
                            .home
                            .update(cx, |home, cx| home.edit_connection(edit.clone(), w, cx));
                    })),
            );
        row(i, cx)
            .child(line)
            .when(missing || blocked.is_some() && live.is_none(), |el| {
                let msg = if missing {
                    "Choose a replacement for the missing VPN.".into()
                } else if let Some(State::Blocked(why)) = blocked.map(|s| &s.state) {
                    why.clone()
                } else {
                    String::new()
                };
                el.child(div().text_xs().text_color(cx.theme().danger).child(msg))
            })
    }
}
