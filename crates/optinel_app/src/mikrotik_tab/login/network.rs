use super::*;
use connection_form::vpn;
use optinel_vpn::{Profile as VpnProfile, Status};

#[derive(PartialEq)]
pub(super) struct SelectedVpn {
    profile: Option<VpnProfile>,
    status: Status,
}

pub(super) fn route_ready(selected: Option<&SelectedVpn>) -> bool {
    selected.is_none_or(|vpn| {
        matches!(
            (&vpn.profile, &vpn.status),
            (Some(profile), Status::Connected(tunnel)) if profile.id == tunnel.profile
        )
    })
}

fn route_error_resolved(message: Option<&RouterMessage>, selected: Option<&SelectedVpn>) -> bool {
    matches!(message, Some(RouterMessage::Failure(Error::Route))) && route_ready(selected)
}

impl Login {
    pub(super) fn selected_vpn(&self, cx: &App) -> Option<SelectedVpn> {
        let id = match self.vpn(cx) {
            Ok(choice) => choice?,
            Err(_) => {
                return Some(SelectedVpn {
                    profile: None,
                    status: Status::Unavailable("Choose a network for this router.".into()),
                });
            }
        };
        let snapshot = vpn::manager().snapshot();
        let profile = snapshot.find(id).cloned();
        let status = if snapshot.ready && profile.is_none() {
            Status::Unavailable("VPN missing. Reload the list and choose a saved profile.".into())
        } else {
            snapshot.state(id)
        };
        Some(SelectedVpn { profile, status })
    }
}

impl RouterTab {
    pub(in crate::mikrotik_tab) fn watch_vpn(&mut self, cx: &mut Context<Self>) {
        let selected = self.login.selected_vpn(cx);
        if self.login.last_vpn != selected {
            if route_error_resolved(self.message.as_ref(), selected.as_ref()) {
                self.message = None;
                self.failed = false;
            }
            self.login.last_vpn = selected;
            cx.notify();
        }
    }

    pub(super) fn network_field(
        &self,
        selected: Option<&SelectedVpn>,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut controls = h_flex().gap_2().child(
            div().flex_1().min_w_0().child(
                Select::new(&self.login.network)
                    .w_full()
                    .cleanable(false)
                    .disabled(self.busy),
            ),
        );
        let mut title = h_flex().gap_2().child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child("Network"),
        );
        if let Some(vpn) = selected {
            let color = if matches!(vpn.status, Status::Connected(_)) {
                cx.theme().success
            } else {
                cx.theme().muted_foreground
            };
            title = title.child(
                div()
                    .text_sm()
                    .text_color(color)
                    .child(vpn::status_label(&vpn.status)),
            );
            if let Some(profile) = &vpn.profile
                && matches!(vpn.status, Status::Offline | Status::Failed(_))
                && !profile.kind.managed()
            {
                controls = controls.child(self.start_vpn_button(profile.clone(), cx));
            }
        }
        let reason = selected.and_then(|s| s.status.reason());
        v_flex()
            .gap_1()
            .child(title)
            .child(
                controls.child(
                    Button::new("mt-routes")
                        .icon(IconName::Refresh)
                        .disabled(self.busy)
                        .tooltip("Reload VPN profiles")
                        .on_click(cx.listener(|s, _, w, cx| {
                            vpn::manager().request_refresh();
                            if let Ok(choice) = s.login.vpn(cx) {
                                s.login.network = routes(choice, w, cx);
                            }
                            cx.notify();
                        })),
                ),
            )
            .when_some(reason, |row, reason| {
                row.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(reason.to_owned()),
                )
            })
    }

    fn start_vpn_button(&self, profile: VpnProfile, cx: &mut Context<Self>) -> Button {
        let allowed = self
            .login
            .current
            .as_ref()
            .is_none_or(|saved| saved.profile.allows_route(Some(profile.id)));
        let hint = if !allowed {
            "Save the new VPN selection before connecting"
        } else if profile.external.is_some() {
            "Connect with NetworkManager using this VPN’s system routes"
        } else {
            "Connect the selected VPN before signing in to the router"
        };
        Button::new("mt-start-vpn")
            .label("Connect VPN")
            .disabled(self.busy || !allowed)
            .tooltip(hint)
            .on_click(cx.listener(move |s, _, w, cx| {
                if s.login.vpn(cx).ok().flatten() == Some(profile.id) {
                    vpn::connect_profile(profile.clone(), w, cx);
                    s.watch_vpn(cx);
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use optinel_vpn::Tunnel;

    #[test]
    fn require_vpn_allows_sign_in_only_with_the_selected_tunnel() {
        assert!(route_ready(None));
        let profile = VpnProfile::default();
        let mut tunnel = Tunnel {
            profile: profile.id,
            activation: "test".into(),
            interface: "wg0".into(),
            index: 2,
            networks: vec![],
            dns: vec![],
        };
        let mut selected = SelectedVpn {
            profile: Some(profile),
            status: Status::Connected(tunnel.clone()),
        };
        assert!(route_ready(Some(&selected)));
        tunnel.profile = Uuid::new_v4();
        for status in [
            Status::Checking,
            Status::Starting,
            Status::Offline,
            Status::Stopping,
            Status::Unavailable("missing".into()),
            Status::Failed("error".into()),
            Status::Unusable("blocked".into()),
            Status::Connected(tunnel),
        ] {
            selected.status = status;
            assert!(!route_ready(Some(&selected)));
        }
    }

    #[test]
    fn vpn_recovery_keeps_other_router_messages() {
        let route = RouterMessage::Failure(Error::Route);
        assert!(route_error_resolved(Some(&route), None));
        let offline = SelectedVpn {
            profile: None,
            status: Status::Offline,
        };
        assert!(!route_error_resolved(Some(&route), Some(&offline)));
        let login = RouterMessage::Failure(Error::Password);
        assert!(!route_error_resolved(Some(&login), None));
        let saved = RouterMessage::from("Router saved in this vault.");
        assert!(!route_error_resolved(Some(&saved), None));
    }
}
