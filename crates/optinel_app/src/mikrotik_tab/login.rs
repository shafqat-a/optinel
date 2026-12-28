mod form;
mod network;
use super::*;
use gpui_component::{
    IndexPath,
    checkbox::Checkbox,
    select::{SearchableVec, Select, SelectItem, SelectState},
};
use one_core::storage::routers::SavedRouter;
use optinel_mikrotik::{Error, WINBOX_PORT};
use optinel_vpn::Uuid;
use zeroize::Zeroizing;

#[derive(Clone)]
struct RouteItem(SharedString, Option<Uuid>);
impl SelectItem for RouteItem {
    type Value = Option<Uuid>;
    fn title(&self) -> SharedString {
        self.0.clone()
    }
    fn value(&self) -> &Self::Value {
        &self.1
    }
}
type Routes = Entity<SelectState<SearchableVec<RouteItem>>>;

pub(super) struct Login {
    host: Field,
    port: Field,
    name: Field,
    username: Field,
    pub(super) password: Field,
    ca: Field,
    winbox: Field,
    protocol: Protocol,
    advanced: bool,
    network: Routes,
    last_vpn: Option<network::SelectedVpn>,
    pub(super) saved: Vec<SavedRouter>,
    pub(super) current: Option<SavedRouter>,
    pub(super) remember: bool,
    pub(super) removing: bool,
    pub(super) persisting: bool,
    pub(super) unlocked: bool,
}

fn routes(choice: Option<Uuid>, w: &mut Window, cx: &mut App) -> Routes {
    let snapshot = connection_form::vpn::manager().snapshot();
    let mut items = vec![RouteItem("System routing".into(), None)];
    for p in &snapshot.profiles {
        items.push(RouteItem(
            format!("Require VPN · {}", p.name).into(),
            Some(p.id),
        ));
    }
    if let Some(id) = choice
        && snapshot.find(id).is_none()
    {
        items.push(RouteItem(
            "Missing VPN · choose a replacement".into(),
            choice,
        ));
    }
    let index = items.iter().position(|x| x.1 == choice).map(IndexPath::new);
    let searchable = items.len() > 7;
    cx.new(|cx| SelectState::new(SearchableVec::new(items), index, w, cx).searchable(searchable))
}

impl Login {
    pub(super) fn new(w: &mut Window, cx: &mut App) -> Self {
        Self {
            host: field("IP address or DNS name", "", false, w, cx),
            port: field("Port", "443", false, w, cx),
            name: field("Use router address", "", false, w, cx),
            username: field("RouterOS username", "", false, w, cx),
            password: field("Router password", "", true, w, cx),
            ca: field(
                "System trust store or absolute PEM file path",
                "",
                false,
                w,
                cx,
            ),
            winbox: field("WinBox port", &WINBOX_PORT.to_string(), false, w, cx),
            protocol: Protocol::Rest,
            advanced: false,
            network: routes(None, w, cx),
            last_vpn: None,
            saved: vec![],
            current: None,
            remember: false,
            removing: false,
            persisting: false,
            unlocked: false,
        }
    }

    pub(super) fn fill(&mut self, saved: Option<SavedRouter>, w: &mut Window, cx: &mut App) {
        let p = saved.as_ref().map(|s| &s.profile);
        self.protocol = p.map(|r| r.protocol).unwrap_or_default();
        set(&self.host, p.map_or("", |r| &r.host), w, cx);
        set(&self.username, p.map_or("", |r| &r.username), w, cx);
        set(&self.name, p.map_or("", |r| &r.name), w, cx);
        set(&self.password, "", w, cx);
        set(&self.port, &p.map_or(443, |r| r.port).to_string(), w, cx);
        set(&self.ca, p.map_or("", |r| &r.ca), w, cx);
        set(
            &self.winbox,
            &p.map_or(WINBOX_PORT, |r| r.winbox_port).to_string(),
            w,
            cx,
        );
        self.network = routes(p.and_then(|r| r.vpn), w, cx);
        self.advanced = p.is_some_and(|p| !p.ca.is_empty() || p.winbox_port != WINBOX_PORT);
        self.remember = saved.as_ref().is_some_and(|r| r.has_password);
        self.current = saved;
        self.removing = false;
    }

    fn vpn(&self, cx: &App) -> optinel_mikrotik::Result<Option<Uuid>> {
        self.network
            .read(cx)
            .selected_value()
            .copied()
            .ok_or(Error::Route)
    }

    pub(super) fn profile(&self, cx: &App) -> optinel_mikrotik::Result<Profile> {
        let mut p = Profile::new(
            &input_value(&self.host, cx),
            &input_value(&self.username, cx),
        )?;
        if let Some(existing) = &self.current {
            p.id = existing.profile.id;
        }
        let name = input_value(&self.name, cx);
        if !name.trim().is_empty() {
            p.name = name.trim().into();
        }
        p.port = input_value(&self.port, cx)
            .trim()
            .parse()
            .map_err(|_| Error::Port)?;
        p.winbox_port = input_value(&self.winbox, cx)
            .trim()
            .parse()
            .map_err(|_| Error::Port)?;
        p.ca = input_value(&self.ca, cx).trim().into();
        p.protocol = self.protocol;
        p.vpn = self.vpn(cx)?;
        p.validate()?;
        Ok(p)
    }

    pub(super) fn external(&self, cx: &App) -> optinel_mikrotik::Result<String> {
        let mut p = Profile::new(&input_value(&self.host, cx), "winbox")?;
        p.winbox_port = input_value(&self.winbox, cx)
            .trim()
            .parse()
            .map_err(|_| Error::Port)?;
        p.vpn = self.vpn(cx)?;
        if self.required_vpn() {
            return Err(Error::ExternalRoute);
        }
        p.winbox_address()
    }

    fn required_vpn(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|s| s.profile.vpn.is_some())
    }
}

impl RouterTab {
    pub(super) fn connect_now(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy
            || self.tour
            || self.client.is_some()
            || !network::route_ready(self.login.selected_vpn(cx).as_ref())
        {
            return;
        }
        let profile = match self.login.profile(cx) {
            Ok(p) => p,
            Err(e) => return self.error(e, cx),
        };
        if self
            .login
            .current
            .as_ref()
            .is_some_and(|s| !s.profile.allows_route(profile.vpn))
        {
            return self.error(
                Error::Invalid("Save the new VPN selection before connecting."),
                cx,
            );
        }
        let pass = Zeroizing::new(input_value(&self.login.password, cx));
        if pass.is_empty()
            && self.login.current.as_ref().is_some_and(|r| r.has_password)
            && self.login.remember
        {
            self.connect_saved(profile, w, cx);
        } else {
            self.start(profile, pass, w, cx);
        }
    }

    pub(super) fn sign_in(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compact = window.viewport_size().width < window.rem_size() * 65.;
        let muted = cx.theme().muted_foreground;
        let page = v_flex()
            .max_w(rems(61.))
            .w_full()
            .gap_4()
            .child(
                h_flex()
                    .gap_3()
                    .child(Icon::new(IconName::MikrotikColor).with_size(px(40.)))
                    .child(
                        v_flex()
                            .flex_1()
                            .child(div().page_title().child("MikroTik"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child("RouterOS connections"),
                            ),
                    )
                    .child(
                        Button::new("mt-demo")
                            .small()
                            .disabled(self.busy)
                            .label("Explore offline")
                            .on_click(cx.listener(|s, _, w, cx| s.show_tour(w, cx))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .w_full()
                    .gap_4()
                    .items_start()
                    .when(compact, |s| s.flex_col_reverse())
                    .child(
                        div()
                            .w(rems(20.))
                            .when(compact, |s| s.w_full())
                            .child(self.saved_panel(cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(compact, |s| s.w_full().flex_none())
                            .child(self.form(cx)),
                    ),
            );
        v_flex()
            .id("mt-connect-view")
            .size_full()
            .bg(cx.theme().muted.opacity(0.28))
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .justify_center()
                    .p_5()
                    .child(page),
            )
            .overflow_y_scrollbar()
    }
}
