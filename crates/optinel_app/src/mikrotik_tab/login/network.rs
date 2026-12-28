use super::*;
use connection_form::vpn;
use optinel_vpn::{Profile as VpnProfile, Status};

#[derive(PartialEq)]
pub(super) struct SelectedVpn {
    profile: Option<VpnProfile>,
    status: Status,
}

impl Login {
    fn selected_vpn(&self, cx: &App) -> Option<SelectedVpn> {
        let id = self.vpn(cx).ok().flatten()?;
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
            self.login.last_vpn = selected;
            cx.notify();
        }
    }

    pub(super) fn network_field(&self, cx: &mut Context<Self>) -> Div {
        let selected = self.login.selected_vpn(cx);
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
        if let Some(vpn) = &selected {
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
        let reason = selected.as_ref().and_then(|s| s.status.reason());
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
