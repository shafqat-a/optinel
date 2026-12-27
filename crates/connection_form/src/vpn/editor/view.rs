use super::*;
use gpui_component::scroll::ScrollableElement;

fn pair(left: impl IntoElement, right: impl IntoElement) -> gpui::Div {
    h_flex()
        .w_full()
        .gap_3()
        .items_start()
        .child(left)
        .child(right)
}

fn combo(label: &str, choices: &Choices) -> gpui::Div {
    labeled(
        label.to_owned(),
        Select::new(choices)
            .accessibility_label(label.to_owned())
            .cleanable(false)
            .w_full()
            .placeholder("Choose an entry"),
    )
}

fn line(label: &str, field: &Text) -> gpui::Div {
    labeled(label.to_owned(), Input::new(field).w_full())
}

impl Editor {
    fn settings(&self, p: &Profile, cx: &mut Context<Self>) -> gpui::Div {
        let mut body = v_flex().gap_2();
        if let Some(ext) = p.kind.importer() {
            body = body.child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(format!("{} settings", p.kind.label())),
                    )
                    .child(
                        Button::new("import-vpn")
                            .small()
                            .ghost()
                            .icon(IconName::FolderOpen)
                            .disabled(self.busy)
                            .label(format!("Import .{ext}"))
                            .on_click(cx.listener(|s, _, w, cx| s.browse(false, w, cx))),
                    ),
            );
        }
        if let Some(file) = &p.imported {
            let filename = std::path::Path::new(&file.path)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            body = body.child(note(
                format!(
                    "{filename} · {}. Keep the original file in place.",
                    file.summary
                ),
                cx,
            ));
        }
        match p.kind {
            Kind::WireGuard => {
                body = body
                    .child(pair(
                        line("Peer endpoint", &self.gateway),
                        line("Tunnel address", &self.address),
                    ))
                    .child(line("Peer public key", &self.identity))
            }
            Kind::OpenVpn => {
                body = body.child(pair(
                    line("Server and port", &self.gateway),
                    combo("Transport", &self.protocol),
                ));
                if p.primary_label().is_some() {
                    body = body.child(line("Username", &self.username));
                }
            }
            Kind::Ikev2 | Kind::L2tp | Kind::Sstp => {
                body = body.child(line("Gateway", &self.gateway)).child(pair(
                    line("Username", &self.username),
                    line(
                        if p.kind == Kind::Ikev2 {
                            "Server identity"
                        } else {
                            "Domain"
                        },
                        &self.identity,
                    ),
                ));
            }
            Kind::Tailscale | Kind::ZeroTier => {
                body = body.child(pair(
                    line(
                        if p.kind == Kind::Tailscale {
                            "Tailnet name or DNS suffix"
                        } else {
                            "Network ID"
                        },
                        &self.gateway,
                    ),
                    line(
                        if p.kind == Kind::Tailscale {
                            "Local device (optional)"
                        } else {
                            "Local node ID (optional)"
                        },
                        &self.identity,
                    ),
                ));
            }
            _ => {
                body = body.child(line(
                    if p.kind == Kind::GlobalProtect {
                        "Portal"
                    } else {
                        "Gateway and port"
                    },
                    &self.gateway,
                ));
                if p.kind == Kind::OpenConnect {
                    body = body.child(combo("Protocol", &self.protocol));
                }
                let group = match (p.kind, p.protocol.as_str()) {
                    (Kind::Fortinet, _) | (Kind::OpenConnect, "fortinet") => "Realm",
                    _ if p.auth == Auth::Provider => "Sign-in path",
                    (Kind::OpenConnect, "f5") => "Domain",
                    (Kind::GlobalProtect, _) | (Kind::OpenConnect, "gp") => "Gateway",
                    (Kind::Pulse, _) | (Kind::OpenConnect, "pulse" | "nc") => "Realm",
                    _ => "Authentication group",
                };
                let username = if p.auth == Auth::Provider {
                    "Username (optional)"
                } else {
                    "Username"
                };
                body = body.child(pair(
                    line(username, &self.username),
                    line(group, &self.identity),
                ));
            }
        }
        if (p.kind.enterprise() || matches!(p.kind, Kind::OpenVpn | Kind::Ikev2 | Kind::Sstp))
            && p.imported.is_none()
        {
            body = body.child(labeled(
                if p.kind == Kind::OpenVpn {
                    "CA certificate"
                } else {
                    "CA certificate (optional)"
                },
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Input::new(&self.ca)))
                    .child(
                        Button::new("vpn-ca")
                            .label("Browse")
                            .disabled(self.busy)
                            .on_click(cx.listener(|s, _, w, cx| s.browse(true, w, cx))),
                    ),
            ));
        }
        body
    }

    fn credentials(&self, p: &Profile, cx: &App) -> gpui::Div {
        let mut section = v_flex().gap_2();
        if p.kind.managed() {
            return section;
        }
        if p.auth == Auth::File {
            return section.child(note(
                "Credentials come from the reviewed configuration.",
                cx,
            ));
        }
        section = section.child(combo("Authentication", &self.auth));
        if p.kind.enterprise() {
            section = section.child(note(
                if p.auth == Auth::Provider {
                    "Complete sign-in in the NetworkManager dialog."
                } else {
                    "For multi-factor or browser sign-in, choose Desktop sign-in."
                },
                cx,
            ));
        }
        if p.auth == Auth::Keychain {
            if !self.has_keys {
                return section.child(note(
                    "Add a password in Keychain or choose Ask when connecting.",
                    cx,
                ));
            }
            let mut row = h_flex().items_start().gap_3();
            if let Some(label) = p.primary_label() {
                row = row.child(combo(label, &self.key));
            }
            if let Some(label) = p.secondary_label() {
                row = row.child(combo(label, &self.extra));
            }
            section = section.child(row);
            if p.secondary_label().is_some() {
                section = section.child(note(
                    "Choose a separate Keychain entry for each secret.",
                    cx,
                ));
            }
        }
        section
    }
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.profile(cx);
        let snap = manager().snapshot();
        let height = (window.viewport_size().height - px(230.)).max(px(170.));
        let show_source = snap.existing.iter().any(|l| l.supports(p.kind)) || p.external.is_some();
        let mut content = v_flex().gap_2().pr_1().child(pair(
            line("Profile name", &self.name),
            combo("VPN type", &self.kind),
        ));
        if show_source {
            content = content.child(combo("Profile source", &self.source));
        }
        if p.external.is_none() {
            content = content
                .child(self.settings(&p, cx))
                .child(self.credentials(&p, cx));
        }
        content = content.child(pair(
            line("Allowed networks", &self.networks),
            line("VPN DNS (optional)", &self.dns),
        ));
        content = content.child(note(options::profile_hint(&p, &snap), cx));
        v_flex()
            .w_full()
            .gap_3()
            .child(
                div()
                    .id("vpn-editor-scroll")
                    .w_full()
                    .max_h(height)
                    .overflow_y_scrollbar()
                    .child(content),
            )
            .when_some(self.issue.clone(), |s, e| s.child(error(e, cx)))
            .when(self.checked && self.issue.is_none(), |s| {
                s.child(note("Fields checked. No connection was started.", cx))
            })
            .child(
                h_flex()
                    .gap_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        Button::new("check-vpn")
                            .ghost()
                            .label("Check fields")
                            .disabled(self.busy)
                            .on_click(cx.listener(|s, _, w, cx| s.submit(false, w, cx))),
                    )
                    .child(div().flex_1())
                    .child(cancel())
                    .child(
                        Button::new("save-vpn")
                            .primary()
                            .label("Save VPN")
                            .disabled(self.busy)
                            .on_click(cx.listener(|s, _, w, cx| s.submit(true, w, cx))),
                    ),
            )
    }
}
