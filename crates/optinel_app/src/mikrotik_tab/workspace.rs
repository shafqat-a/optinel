use super::*;

impl RouterTab {
    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active = cx.theme().primary;
        let muted = cx.theme().muted_foreground;
        let hover = cx.theme().muted;
        let mut list = v_flex()
            .id("mt-menu")
            .h_full()
            .flex_shrink_0()
            .w(rems(11.25))
            .bg(hover.opacity(0.32))
            .border_r_1()
            .border_color(cx.theme().border)
            .p_2()
            .gap_0p5();
        for (i, &section) in Section::ALL.iter().enumerate() {
            let title = match section {
                Resources => Some("Router"),
                Interfaces => Some("Network"),
                Addresses => Some("IP"),
                Firewall => Some("Policy"),
                Health => Some("System"),
                _ => None,
            };
            if let Some(group) = title {
                list = list.child(
                    div()
                        .px_2()
                        .mt_2()
                        .mb_1()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(muted)
                        .child(group),
                );
            }
            let on = self.section == section;
            list = list.child(
                h_flex()
                    .id(("mt-menu-item", i))
                    .flex_shrink_0()
                    .h(rems(2.))
                    .rounded_md()
                    .gap_2()
                    .px_2()
                    .cursor_pointer()
                    .text_sm()
                    .hover(|s| s.bg(hover))
                    .when(on, |s| {
                        s.bg(active.opacity(0.12))
                            .text_color(active)
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(glyph(section).mono().with_size(px(15.)))
                    .child(div().truncate().child(section.title()))
                    .on_click(cx.listener(move |s, _, w, cx| s.open(section, w, cx))),
            );
        }
        list.overflow_y_scrollbar()
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let destination = self
            .client
            .as_ref()
            .map(|client| {
                let p = client.profile();
                format!("{} · {} · ", p.authority(), p.protocol.label())
            })
            .unwrap_or_default();
        h_flex()
            .w_full()
            .flex_shrink_0()
            .py_3()
            .px_4()
            .gap_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Icon::new(IconName::MikrotikColor).with_size(px(32.)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .section_title()
                            .truncate()
                            .child(self.identity.clone()),
                    )
                    .child(div().text_xs().text_color(muted).truncate().child(format!(
                        "{destination}{} · RouterOS {}",
                        self.resources.get("board-name"),
                        self.resources.get("version")
                    ))),
            )
            .child(self.controls(cx))
    }

    pub(super) fn workspace(&self, cx: &mut Context<Self>) -> Div {
        let mut body = v_flex()
            .id("mt-data")
            .flex_1()
            .min_w_0()
            .h_full()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .p_4()
            .gap_3();
        if let Some(message) = &self.message {
            let color = if self.failed {
                cx.theme().danger
            } else {
                cx.theme().primary
            };
            body = body.child(
                div()
                    .flex_shrink_0()
                    .text_sm()
                    .text_color(color)
                    .child(message.clone()),
            );
        }
        if self.section == Resources
            && self.editor.is_none()
            && self.choosing.is_none()
            && self.selected.is_none()
        {
            body = body.child(self.overview(cx));
        }
        if self.editor.is_some() {
            body = body.child(self.render_editor(cx));
        } else {
            body = body.child(self.table_header(cx));
            if self.choosing.is_some() {
                body = body.child(self.picker(cx));
            }
            if let Some(i) = self.selected {
                body = body.child(self.detail(i, cx));
            }
            if !self.rows.is_empty() || (!self.busy && !self.failed) {
                body = body.child(self.table(cx));
            }
        }
        v_flex().size_full().min_h_0().child(self.header(cx)).child(
            h_flex()
                .w_full()
                .flex_1()
                .min_h_0()
                .items_start()
                .child(self.sidebar(cx))
                .child(body.vertical_scrollbar(&self.scroll)),
        )
    }

    fn new_router(&self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(|cx| RouterTab::new(self.unlock.clone(), window, cx));
        cx.emit(TabContentEvent::OpenTab {
            tab: TabItem::new(format!("mikrotik-{}", uuid::Uuid::new_v4()), "home", view),
            mode: TabOpenMode::Activate,
        });
    }

    fn controls(&self, cx: &mut Context<Self>) -> Div {
        let mut row = h_flex().gap_2();
        if self.tour {
            row = row.child(badge("Offline preview", cx.theme().primary));
        } else {
            let color = if self.failed {
                cx.theme().danger
            } else {
                cx.theme().success
            };
            let state = if self.failed {
                "Paused"
            } else if self.busy {
                "Updating"
            } else {
                "Connected"
            };
            row = row
                .child(badge(state, color))
                .child(
                    Button::new("mt-auto")
                        .small()
                        .ghost()
                        .label(if self.automatic {
                            "Auto · 5s"
                        } else {
                            "Manual"
                        })
                        .tooltip("Toggle automatic refresh")
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.automatic = !s.automatic;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("mt-fetch")
                        .small()
                        .icon(IconName::Refresh)
                        .tooltip("Refresh now")
                        .disabled(self.busy || self.editor.is_some())
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.message = None;
                            s.fetch(cx);
                        })),
                );
        }
        row.child(
            Button::new("mt-router-tab")
                .small()
                .icon(IconName::Plus)
                .tooltip("New router tab")
                .on_click(cx.listener(|s, _, w, cx| s.new_router(w, cx))),
        )
        .child(
            Button::new("mt-close")
                .small()
                .label(if self.tour {
                    "Connect to router"
                } else {
                    "Disconnect"
                })
                .disabled(self.busy && self.editor.is_some())
                .on_click(cx.listener(|s, _, _, cx| s.disconnect(cx))),
        )
    }
}

fn glyph(section: Section) -> IconName {
    match section {
        Resources => IconName::Home,
        Interfaces | Bridges | BridgePorts | Vlans | Wifi => IconName::Network,
        Addresses | Arp | Ipv6 | Routes => IconName::Globe,
        Firewall | Nat | Lists => IconName::VpnShield,
        Health | Queues => IconName::Monitor,
        Dhcp | Dns | Packages => IconName::ServerLine,
        Log => IconName::SquareTerminal,
        Identity => IconName::Settings,
    }
}
