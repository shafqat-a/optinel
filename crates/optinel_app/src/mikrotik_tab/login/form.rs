use super::*;

fn caption(label: &str) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(label.to_owned())
}
fn item(label: &str, input: &Field, busy: bool) -> Div {
    v_flex()
        .min_w_0()
        .flex_1()
        .gap_1()
        .child(caption(label))
        .child(Input::new(input).disabled(busy).w_full())
}

impl RouterTab {
    fn choose_ca(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let files = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select trusted CA certificate".into()),
        });
        cx.spawn_in(window, async move |tab, cx| {
            let Ok(Ok(Some(paths))) = files.await else {
                return;
            };
            let Some(path) = paths.first().and_then(|p| p.to_str()) else {
                return;
            };
            let _ = tab.update_in(cx, |s, w, cx| {
                if !s.busy && s.client.is_none() && !s.tour {
                    set(&s.login.ca, path, w, cx);
                    s.message = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn services(&self, cx: &mut Context<Self>) -> Div {
        let mut row = h_flex().gap_1().p_1().rounded_lg().bg(cx.theme().muted);
        for (i, protocol) in [Protocol::Rest, Protocol::ApiSsl].into_iter().enumerate() {
            let on = protocol == self.login.protocol;
            row = row.child(
                Button::new(("mt-protocol", i))
                    .flex_1()
                    .small()
                    .label(protocol.label())
                    .when(!on, |s| s.ghost())
                    .disabled(self.busy)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if s.login.protocol != protocol {
                            s.login.protocol = protocol;
                            set(&s.login.port, &protocol.port().to_string(), w, cx);
                        }
                        s.message = None;
                        cx.notify();
                    })),
            );
        }
        row
    }

    fn credentials(&self, cx: &mut Context<Self>) -> Div {
        let l = &self.login;
        let saved = l.remember && l.current.as_ref().is_some_and(|s| s.has_password);
        let pw_title = if saved {
            "Password · saved"
        } else {
            "Password"
        };
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .items_end()
                    .child(item("Connect to", &l.host, self.busy))
                    .child(
                        v_flex()
                            .gap_1()
                            .w(rems(6.))
                            .child(caption("Port"))
                            .child(Input::new(&l.port).disabled(self.busy).w_full()),
                    ),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(item("Username", &l.username, self.busy))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(caption(pw_title))
                            .child(
                                Input::new(&l.password)
                                    .mask_toggle()
                                    .disabled(self.busy)
                                    .w_full(),
                            ),
                    ),
            )
            .child(
                v_flex().gap_1().child(caption("Network")).child(
                    h_flex()
                        .gap_2()
                        .child(
                            div().flex_1().min_w_0().child(
                                Select::new(&l.network)
                                    .w_full()
                                    .cleanable(false)
                                    .disabled(self.busy),
                            ),
                        )
                        .child(
                            Button::new("mt-routes")
                                .icon(IconName::Refresh)
                                .disabled(self.busy)
                                .tooltip("Reload VPN profiles")
                                .on_click(cx.listener(|s, _, w, cx| {
                                    if let Ok(choice) = s.login.vpn(cx) {
                                        s.login.network = routes(choice, w, cx);
                                    }
                                    cx.notify();
                                })),
                        ),
                ),
            )
    }

    pub(super) fn form(&self, cx: &mut Context<Self>) -> Div {
        let l = &self.login;
        let muted = cx.theme().muted_foreground;
        let service = match l.protocol {
            Protocol::Rest => "RouterOS 7 · www-ssl with a trusted certificate",
            Protocol::ApiSsl => "RouterOS · api-ssl with a trusted certificate",
        };
        let color = if self.failed {
            cx.theme().danger
        } else {
            cx.theme().primary
        };
        let mut body = panel(cx)
            .bg(cx.theme().background)
            .child(self.services(cx))
            .child(div().text_sm().text_color(muted).child(service))
            .child(self.credentials(cx))
            .child(item("Profile name", &l.name, self.busy))
            .child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .justify_between()
                    .child(
                        Checkbox::new("mt-remember")
                            .checked(l.remember)
                            .label("Include password when saving")
                            .disabled(self.busy)
                            .on_click(cx.listener(|s, checked: &bool, _, cx| {
                                s.login.remember = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("mt-advanced")
                            .small()
                            .ghost()
                            .icon(if l.advanced {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .label("Certificate and WinBox")
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.login.advanced = !s.login.advanced;
                                cx.notify();
                            })),
                    ),
            )
            .when(l.advanced, |s| {
                s.child(
                    h_flex()
                        .gap_2()
                        .items_end()
                        .child(item("Trusted CA · PEM file", &l.ca, self.busy))
                        .child(
                            Button::new("mt-browse-ca")
                                .label("Browse…")
                                .disabled(self.busy)
                                .on_click(cx.listener(|s, _, w, cx| s.choose_ca(w, cx))),
                        )
                        .child(v_flex().w(rems(7.)).child(item(
                            "WinBox port",
                            &l.winbox,
                            self.busy,
                        ))),
                )
            });
        if let Some(message) = &self.message {
            body = body.child(div().text_sm().text_color(color).child(message.clone()));
        }
        body.child(self.form_buttons(cx))
    }

    fn form_buttons(&self, cx: &mut Context<Self>) -> Div {
        let blocked = self.login.required_vpn() || self.login.vpn(cx).ok() != Some(None);
        let mut buttons = h_flex()
            .gap_2()
            .flex_wrap()
            .child(
                Button::new("mt-winbox")
                    .ghost()
                    .small()
                    .icon(IconName::ExternalLink)
                    .label("Open WinBox")
                    .tooltip(if blocked {
                        "WinBox cannot enforce a VPN route"
                    } else {
                        "Open the external app with only the address"
                    })
                    .disabled(blocked || self.busy)
                    .on_click(cx.listener(|s, _, _, cx| s.winbox(cx))),
            )
            .child(div().flex_1());
        if self.busy {
            buttons = buttons.child(
                Button::new("mt-cancel")
                    .label("Cancel")
                    .disabled(self.login.persisting)
                    .on_click(cx.listener(|s, _, _, cx| s.disconnect(cx))),
            );
        } else {
            buttons = buttons.child(
                Button::new("mt-save")
                    .label(if self.login.current.is_some() {
                        "Save changes"
                    } else {
                        "Save router"
                    })
                    .on_click(cx.listener(|s, _, w, cx| s.save(w, cx))),
            );
        }
        buttons.child(
            Button::new("mt-connect")
                .primary()
                .disabled(self.busy)
                .label(if self.busy { "Working…" } else { "Connect" })
                .on_click(cx.listener(|s, _, w, cx| s.connect_now(w, cx))),
        )
    }
}
