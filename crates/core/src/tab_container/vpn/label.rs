#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Opening,
    Ready,
    Blocked,
    Closed,
}

impl Phase {
    pub(super) fn chip(self, profile: &str) -> &str {
        match self {
            Self::Opening | Self::Ready => profile,
            Self::Blocked => "Blocked",
            Self::Closed => "Ended",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Opening => "VPN connecting",
            Self::Ready => "VPN connected",
            Self::Blocked => "VPN blocked",
            Self::Closed => "VPN session ended",
        }
    }
}

pub(super) fn compact_badges(width_rems: f32, regular: usize, pinned: usize) -> bool {
    // Allow for the window controls and pinned tabs before sharing space
    // among the titles. A full VPN name must not squeeze out the hostname.
    const CONTROLS: f32 = 20.;
    const PINNED_TAB: f32 = 5.;
    const LABELED_TAB: f32 = 13.5;
    const COMPACT_WINDOW: f32 = 57.5;
    let chrome = CONTROLS + PINNED_TAB * pinned as f32;
    let needed = chrome + LABELED_TAB * regular as f32;
    width_rems < needed.max(COMPACT_WINDOW)
}

pub(super) fn caption(title: &str, profile: &str, phase: Phase) -> String {
    match phase {
        Phase::Ready => format!("{title} · {profile}"),
        Phase::Opening => format!("{title} · {profile} · Connecting"),
        _ => format!("{title} · {profile} · {}", phase.chip(profile)),
    }
}

pub(super) fn location(tab: usize, pane: Option<u64>) -> String {
    match pane {
        Some(pane) => format!("Tab {tab} · Pane {pane}"),
        None => format!("Tab {tab}"),
    }
}

pub(super) fn pane(number: u64, title: &str, profile: &str, state: Phase) -> String {
    match state {
        Phase::Opening | Phase::Ready => format!("{number} · {profile} · {title}"),
        _ => format!("{number} · {} · {profile} · {title}", state.chip(profile)),
    }
}

pub(super) fn detail(name: &str, kind: &str, phase: Phase, pinned: bool) -> String {
    let policy = if pinned {
        "Required VPN"
    } else {
        "Selected for this session"
    };
    let divider = if kind.is_empty() { "" } else { " · " };
    format!("{} · {name}\n{kind}{divider}{policy}", phase.description())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowded_tabs_keep_room_for_the_host_at_the_current_font_scale() {
        assert!(compact_badges(868. / 16., 2, 1));
        assert!(!compact_badges(1280. / 16., 4, 1));
        assert!(compact_badges(1280. / 16., 5, 1));
        assert!(!compact_badges(1580. / 16., 5, 1));
        assert!(compact_badges(1580. / 20., 5, 1));
    }

    #[test]
    fn split_location_and_caption_use_the_same_number_and_original_route() {
        assert_eq!(location(4, None), "Tab 4");
        assert_eq!(location(4, Some(2)), "Tab 4 · Pane 2");
        assert_eq!(pane(2, "Build", "East", Phase::Ready), "2 · East · Build");
        assert_eq!(
            pane(3, "Build", "East", Phase::Blocked),
            "3 · Blocked · East · Build"
        );
        assert_eq!(
            pane(1, "Build", "West", Phase::Closed),
            "1 · Ended · West · Build"
        );
    }

    #[test]
    fn same_title_with_distinct_vpns_is_searchable_without_renaming_tabs() {
        let first = caption("Office desktop", "Client East", Phase::Ready);
        let second = caption("Office desktop", "Gateway South", Phase::Ready);
        assert_eq!(first, "Office desktop · Client East");
        assert_eq!(second, "Office desktop · Gateway South");
        assert_ne!(first, second);
        assert_eq!(
            caption("Office", "Dev Lab", Phase::Blocked),
            "Office · Dev Lab · Blocked"
        );
    }

    #[test]
    fn compact_or_inactive_tabs_distinguish_opening_closed_and_blocked() {
        assert_eq!(Phase::Ready.chip("Office"), "Office");
        assert_eq!(Phase::Opening.chip("Office"), "Office");
        assert_eq!(Phase::Closed.chip("Office"), "Ended");
        assert_eq!(Phase::Blocked.chip("Office"), "Blocked");
        assert_eq!(
            detail("Client East", "WireGuard", Phase::Ready, false),
            "VPN connected · Client East\nWireGuard · Selected for this session"
        );
        assert_eq!(
            detail("Office", "L2TP/IPsec", Phase::Blocked, true),
            "VPN blocked · Office\nL2TP/IPsec · Required VPN"
        );
        assert!(detail("Lab", "", Phase::Closed, false).contains("ended"));
        assert!(!detail("Lab", "", Phase::Closed, false).contains(" ·  ·"));
    }
}
