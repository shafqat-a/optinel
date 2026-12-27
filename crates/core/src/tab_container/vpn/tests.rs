use super::*;
use optinel_vpn::{Tunnel, authorize, reconcile, stop_session};

#[test]
fn routed_tabs_budget_for_both_short_and_long_titles() {
    let base = (px(60.), px(172.));
    assert_eq!(routed_width(base, px(16.), false), (px(224.), px(316.)));
    assert_eq!(routed_width(base, px(16.), true), (px(168.), px(204.)));
    let long = (px(60.), px(TAB_HARD_MAX_WIDTH));
    assert_eq!(routed_width(long, px(16.), false).1, long.1);
}

#[test]
fn badge_state_follows_one_ticket_and_never_borrows_another_profile_name() {
    let profile = Profile {
        name: "Client East".into(),
        ..Default::default()
    };
    let other = Profile {
        name: "Other".into(),
        ..Default::default()
    };
    let tunnel = Tunnel {
        profile: profile.id,
        activation: "lab".into(),
        interface: "fixture".into(),
        index: 2,
        networks: vec!["10.0.0.0/8".parse().unwrap()],
        dns: vec![],
    };
    let route = authorize(Route::Ask, &tunnel, None, "Test", "10.0.0.1", 22).unwrap();
    let badge = TabRoute::new(route, Some(&profile));
    let wrong = TabRoute::new(route, Some(&other));
    assert_eq!(badge.phase(), Some(Phase::Opening));
    let tooltip = badge.message();
    assert_eq!(
        tooltip,
        "VPN · Client East\nWireGuard · Selected for this session"
    );
    assert!(!wrong.message().contains("Other"));
    assert_eq!(badge.window_title("Desktop"), "Desktop · Client East");
    assert_eq!(wrong.window_title("Desktop"), "Desktop");
    assert!(badge.blocked_reason().is_none());
    reconcile(profile.id, None);
    assert_eq!(badge.phase(), Some(Phase::Blocked));
    assert!(badge.blocked_reason().unwrap().contains("VPN disconnected"));
    assert_eq!(badge.window_title("Desktop"), "Desktop · Client East");
    assert_eq!(badge.message(), tooltip);
    stop_session(badge.ticket().unwrap());
    assert_eq!(badge.phase(), Some(Phase::Closed));
    assert!(badge.blocked_reason().is_none());
    assert_eq!(badge.message(), tooltip);
}

#[test]
fn missing_authorization_is_never_drawn_as_connected() {
    assert_eq!(TabRoute::new(Route::System, None).phase(), None);
    let required = TabRoute::new(Route::Require(Uuid::new_v4()), None);
    assert_eq!(required.phase(), Some(Phase::Blocked));
    assert!(required.message().contains("Required VPN"));
}
