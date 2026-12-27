//! Session-only route labels. A tab's title, metadata and saved route never
//! acquire a VPN name or a runtime ticket from the presentation layer.
use super::*;
use optinel_vpn::{Profile, Route, State, Uuid};
use std::time::Duration;

mod label;
use label::Phase;

const POLL_INTERVAL: Duration = Duration::from_millis(450);

/// Captured at launch. Only the state of this exact ticket changes while the
/// tab is open, even if another tab uses the same saved host or replaces it.
#[derive(Clone)]
pub struct TabRoute {
    route: Route,
    name: SharedString,
    kind: &'static str,
}

impl TabRoute {
    pub fn new(route: Route, selected: Option<&Profile>) -> Self {
        let profile = selected.filter(|profile| route.context() == Some(profile.id));
        Self {
            route,
            name: profile.map_or_else(|| "VPN".into(), |p| p.name.clone().into()),
            kind: profile.map_or("", |p| p.kind.label()),
        }
    }

    pub fn ticket(&self) -> Option<Uuid> {
        self.route.ticket()
    }

    pub fn window_title(&self, title: &str) -> String {
        if self.kind.is_empty() {
            title.to_owned()
        } else {
            format!("{title} · {}", self.name)
        }
    }

    pub fn blocked_reason(&self) -> Option<String> {
        match self.route.session_state() {
            Some(State::Blocked(reason)) => Some(reason),
            _ => None,
        }
    }

    pub fn pane_title(&self, pane: u64, title: SharedString) -> SharedString {
        match self.phase() {
            Some(state) => label::pane(pane, &title, &self.name, state).into(),
            None => title,
        }
    }

    fn phase(&self) -> Option<Phase> {
        if self.route.is_system() {
            return None;
        }
        Some(match self.route.session_state() {
            Some(State::Connected) => Phase::Ready,
            Some(State::Starting) => Phase::Opening,
            Some(State::Blocked(_)) => Phase::Blocked,
            None if self.ticket().is_none() => Phase::Blocked,
            None | Some(State::Ended) => Phase::Closed,
        })
    }

    fn message(&self) -> String {
        if self.route.is_system() {
            return "System routing".to_owned();
        }
        label::detail(&self.name, self.kind, self.route.required().is_some())
    }

    pub(super) fn badge(&self, compact: bool, cx: &App) -> Option<Div> {
        let phase = self.phase()?;
        let color = match phase {
            Phase::Opening => cx.theme().muted_foreground,
            Phase::Ready => cx.theme().primary,
            Phase::Blocked => cx.theme().danger,
            Phase::Closed => cx.theme().muted_foreground,
        };
        let label = phase.chip(&self.name).to_owned();
        let icon = if phase == Phase::Blocked {
            IconName::TriangleAlert
        } else {
            IconName::VpnShield
        };
        Some(
            h_flex()
                .min_w_0()
                .max_w(gpui::rems(8.25))
                .flex_shrink_0()
                .gap_1()
                .px_1()
                .h(gpui::rems(1.25))
                .rounded_md()
                .bg(color.opacity(0.11))
                .text_color(color)
                .child(icon.mono().with_size(IconSize::Small).text_color(color))
                .when(!compact, |s| {
                    s.child(div().min_w_0().truncate().text_xs().child(label))
                }),
        )
    }
}

// The standard tab width estimate only counts the title and connection icons.
// Preserve a readable part of the hostname even in a crowded tab strip.
pub(super) fn routed_width(
    bounds: (Pixels, Pixels),
    rem: Pixels,
    compact: bool,
) -> (Pixels, Pixels) {
    let (minimum, allowance) = if compact { (10.5, 2.) } else { (14., 9.) };
    let min = bounds.0.max(rem * minimum);
    let max = (bounds.1 + rem * allowance).min(px(TAB_HARD_MAX_WIDTH));
    (min, max.max(min))
}

pub(super) fn tooltip(title: SharedString, route: Option<&TabRoute>) -> Tooltip {
    let Some(route) = route else {
        return Tooltip::new(title);
    };
    // A tooltip can stay open across a disconnect. Only show the fixed route
    // here and let the tab badge report changes to the live session.
    Tooltip::new(format!("{title}\n{}", route.message()))
}

impl TabItem {
    pub(super) fn switcher_title(&self, cx: &App) -> SharedString {
        let title = self.title(cx);
        let title = if title.is_empty() {
            self.title_tooltip(cx)
        } else {
            title
        };
        if let Some(path) = self.content().tab_route(cx)
            && let Some(phase) = path.phase()
        {
            return label::caption(&title, &path.name, phase).into();
        }
        title
    }
}

impl TabContainer {
    pub(super) fn compact_vpn_badges(&self, window: &Window) -> bool {
        label::compact_badges(
            f32::from(window.viewport_size().width) / f32::from(window.rem_size()),
            self.tabs.len(),
            self.pinned_tabs.len(),
        )
    }

    fn vpn_owner<T: 'static>(
        &self,
        ticket: Uuid,
        cx: &Context<T>,
    ) -> Option<(&TabItem, usize, Option<u64>)> {
        // This matches the pinned-first numbering displayed in the tab bar.
        self.pinned_tabs
            .iter()
            .chain(&self.tabs)
            .enumerate()
            .find_map(|(index, tab)| {
                // The dashboard asks from its own render pass. Its entity is
                // already mutably borrowed, but it still counts as a tab.
                if tab.content().content_id(cx) == cx.entity_id() {
                    return None;
                }
                tab.content()
                    .vpn_sessions(cx)
                    .into_iter()
                    .find_map(|(route, pane)| {
                        (route.ticket() == Some(ticket)).then_some((tab, index + 1, pane))
                    })
            })
    }

    pub fn vpn_session_location<T: 'static>(
        &self,
        ticket: Uuid,
        cx: &Context<T>,
    ) -> Option<String> {
        self.vpn_owner(ticket, cx)
            .map(|(_, number, pane)| label::location(number, pane))
    }

    /// Return to the exact SSH pane or desktop selected on the VPN page.
    pub fn show_vpn_session(
        &mut self,
        ticket: Uuid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((tab, _, _)) = self.vpn_owner(ticket, cx) else {
            return false;
        };
        let id = tab.id();
        let content = tab.content().clone();
        if !self.activate_pinned_tab_by_id(&id, window, cx) {
            self.activate_tab_by_id(&id, window, cx);
        }
        content.focus_vpn_session(ticket, window, cx);
        true
    }

    pub(super) fn has_vpn_tab(&self, cx: &App) -> bool {
        self.pinned_tabs
            .iter()
            .chain(&self.tabs)
            .any(|tab| !tab.content().vpn_sessions(cx).is_empty())
    }

    fn vpn_states(&self, cx: &App) -> Vec<(Uuid, Phase)> {
        self.pinned_tabs
            .iter()
            .chain(&self.tabs)
            .flat_map(|tab| tab.content().vpn_sessions(cx))
            .filter_map(|(route, _)| Some((route.ticket()?, route.phase()?)))
            .collect()
    }

    // One lightweight watcher per workspace. No network calls or redraws on
    // steady state. This also covers background tabs with no terminal output.
    pub(super) fn watch_vpn_tabs(&mut self, cx: &mut Context<Self>) {
        if self.watching_vpn {
            return;
        }
        self.watching_vpn = true;
        cx.spawn(async move |this, cx| {
            let mut previous = Vec::new();
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                let again = this.update(cx, |tabs, cx| {
                    let state = tabs.vpn_states(cx);
                    tabs.watching_vpn = !state.is_empty();
                    if state != previous {
                        previous = state;
                        cx.notify();
                    }
                    tabs.watching_vpn
                });
                if !matches!(again, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
