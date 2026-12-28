use super::*;
use gpui_component::scroll::ScrollableElement;

impl Launch {
    fn route(&self, p: &Profile, cx: &mut Context<Self>) -> impl IntoElement {
        let id = p.id;
        let state = self.current.state(id);
        let selected = self.selected == Some(id);
        let disabled = matches!(
            state,
            Status::Unavailable(_) | Status::Unusable(_) | Status::Stopping
        );
        let online = matches!(state, Status::Connected(_));
        let theme = cx.theme();
        let border = if selected {
            theme.primary
        } else {
            theme.border
        };
        let color = if online {
            theme.success
        } else {
            theme.muted_foreground
        };
        let row = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                IconName::VpnShield
                    .mono()
                    .with_size(px(18.0))
                    .text_color(if selected {
                        theme.primary
                    } else {
                        theme.muted_foreground
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(p.name.clone()),
                    )
                    .child(note(p.kind.label(), cx)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(color)
                    .child(status_label(&state)),
            )
            .when(selected, |row| {
                row.child(
                    IconName::Check
                        .mono()
                        .with_size(px(15.0))
                        .text_color(theme.primary),
                )
            });
        v_flex()
            .gap_1()
            .child(
                Button::new(("vpn-route", id.as_u128() as usize))
                    .w_full()
                    .h(rems(3.65))
                    .justify_start()
                    .border_1()
                    .border_color(border)
                    .disabled(disabled || self.pending)
                    .child(row)
                    .on_click(cx.listener(move |s, _, w, cx| s.choose(id, w, cx))),
            )
            .when_some(
                state.reason().filter(|why| {
                    Some(*why) != self.current.error.as_deref()
                        && Some(*why) != self.problem.as_deref()
                }),
                |s, why| s.child(note(why.to_owned(), cx)),
            )
    }
}

impl Render for Launch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected.and_then(|id| self.current.find(id).cloned());
        let state = selected
            .as_ref()
            .map_or(Status::Checking, |p| self.current.state(p.id));
        let desktop = selected.as_ref().is_some_and(|p| {
            p.external.is_some() || (p.kind.enterprise() && p.auth == Auth::Provider)
        });
        let ready = matches!(
            state,
            Status::Offline | Status::Failed(_) | Status::Starting | Status::Connected(_)
        );
        let offline = matches!(state, Status::Offline | Status::Failed(_));
        let missing = self.fixed && selected.is_none() && self.current.ready;
        let mut rows = v_flex().gap_2();
        if let Some((target, _)) = &self.target {
            rows = rows.child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(target.name.clone()),
                    )
                    .child(note(
                        if self.fixed {
                            "Only the required VPN can be used."
                        } else {
                            "Your choice applies to this session only."
                        },
                        cx,
                    )),
            );
        }
        for p in &self.current.profiles {
            if (!self.fixed && !self.pending) || self.selected == Some(p.id) {
                rows = rows.child(self.route(p, cx));
            }
        }
        if !self.fixed && !self.pending {
            rows = rows.child(
                Button::new("new-launch-vpn")
                    .ghost()
                    .label("New VPN")
                    .icon(IconName::Plus)
                    .on_click(cx.listener(|s, _, w, cx| s.create(w, cx))),
            );
        }
        if missing {
            rows = rows.child(error(
                "This VPN is missing. Open VPNs and choose a replacement for the saved route.",
                cx,
            ));
        } else if let Some(p) = selected
            && offline
            && !self.pending
        {
            if self.target.is_some() {
                rows = rows.child(note(
                    "Optinel will start the VPN first and keep it connected after you close the remote session.",
                    cx,
                ));
            }
            if p.external.is_some() {
                rows = rows.child(note(
                    "NetworkManager will use the saved system VPN. Its routes also apply to other apps.",
                    cx,
                ));
            } else if p.auth == Auth::Ask {
                for (title, field) in [
                    (p.primary_label(), &self.primary),
                    (p.secondary_label(), &self.secondary),
                ] {
                    if let Some(title) = title {
                        rows = rows.child(labeled(title, Input::new(field).mask_toggle().w_full()));
                    }
                }
            } else if desktop {
                rows = rows.child(note("Complete sign-in in the NetworkManager dialog.", cx));
            } else if p.auth == Auth::Keychain {
                rows = rows.child(note(
                    "Optinel will use your VPN credentials from Keychain.",
                    cx,
                ));
            }
        }
        if self.pending {
            rows = rows.child(note(
                if self.external_login.is_some() {
                    "Waiting for the selected password manager. Approve any sign-in request."
                } else if desktop {
                    "Connecting through NetworkManager. Complete any sign-in prompt…"
                } else {
                    "Waiting for a verified VPN connection…"
                },
                cx,
            ));
        }
        let title = if self.pending {
            "Connecting…"
        } else if offline && self.target.is_some() {
            "Connect both"
        } else {
            "Connect"
        };
        let issue = self.problem.clone().or_else(|| self.current.error.clone());
        v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .id("vpn-launch-options")
                    .max_h((window.viewport_size().height - px(220.)).max(px(150.)))
                    .overflow_y_scrollbar()
                    .child(rows),
            )
            .when_some(issue, |s, e| s.child(error(e, cx)))
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(cancel())
                    .child(
                        Button::new("vpn-continue")
                            .primary()
                            .label(title)
                            .disabled(!ready || self.pending || missing)
                            .on_click(cx.listener(|s, _, w, cx| {
                                if let Err(e) = s.submit(w, cx) {
                                    s.problem = Some(e.to_string());
                                }
                                cx.notify();
                            })),
                    ),
            )
    }
}
