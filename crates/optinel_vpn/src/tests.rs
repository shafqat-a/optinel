use super::*;
use uuid::Uuid;

#[test]
fn old_entries_and_unknown_rules_are_distinct() {
    assert_eq!(Route::default(), Route::System);
    assert!(serde_json::from_str::<Route>(r#""typo""#).is_err());
    let id = Uuid::new_v4();
    let saved = Route::Require(id);
    let json = serde_json::to_string(&saved).unwrap();
    assert_eq!(serde_json::from_str::<Route>(&json).unwrap(), saved);
    assert_eq!(json, format!(r#"{{"require":"{id}"}}"#));
}

#[test]
fn choosing_once_does_not_change_the_rule_or_cross_profiles() {
    let profile = Uuid::new_v4();
    let lease = Uuid::new_v4();
    let route = Route::Ask.select(profile, lease).unwrap();
    assert_eq!(route.saved(), Route::Ask);
    assert_eq!(route.ticket().unwrap(), lease);
    assert!(
        Route::Require(Uuid::new_v4())
            .select(profile, lease)
            .is_err()
    );
    assert!(Route::System.select(profile, lease).is_err());
    assert_eq!(
        Route::Require(profile)
            .select(profile, lease)
            .unwrap()
            .saved(),
        Route::Require(profile)
    );
}

#[tokio::test]
async fn a_rule_without_a_live_ticket_never_opens_a_socket() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let id = Uuid::new_v4();
    for rule in [
        Route::Ask,
        Route::Require(id),
        Route::Ask.select(id, Uuid::new_v4()).unwrap(),
    ] {
        assert!(connect(rule, "127.0.0.1", port).await.is_err());
    }
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(30), listener.accept())
            .await
            .is_err()
    );
}

fn example() -> Tunnel {
    Tunnel {
        profile: Uuid::new_v4(),
        activation: "/active/44".into(),
        interface: "wg-example".into(),
        index: 7,
        networks: vec!["10.0.0.0/8".parse().unwrap(), "fd01::/32".parse().unwrap()],
        dns: vec!["10.1.0.53".parse().unwrap()],
    }
}

#[test]
fn overlapping_networks_do_not_share_sessions_or_a_replacement_tunnel() {
    let a = example();
    let b = example();
    let start =
        |t: &Tunnel| authorize(Route::Ask, t, Some(1), "Desktop", "10.20.0.12", 3389).unwrap();
    let first = start(&a);
    let second = start(&b);
    assert_ne!(first.context(), second.context());
    assert_eq!(start(&a).context(), first.context());
    assert_ne!(start(&a), first);
    assert!(first.check_target("10.20.0.12", 3389).is_ok());
    assert!(first.check_target("10.20.0.13", 3389).is_err());
    assert!(first.check_target("10.20.0.12", 22).is_err());
    let mut replacement = a.clone();
    replacement.activation = "/active/99".into();
    reconcile(a.profile, Some(&replacement));
    assert!(first.check_target("10.20.0.12", 3389).is_err());
    assert!(second.check_target("10.20.0.12", 3389).is_ok());
    assert!(start(&replacement).check_target("10.20.0.12", 3389).is_ok());
    stop_session(second.ticket().unwrap());
    assert!(second.check_target("10.20.0.12", 3389).is_err());
}

#[test]
fn route_scope_checks_both_families_and_excludes_local_destinations() {
    let mut tunnel = example();
    for ip in ["10.0.0.14", "fd01::42"] {
        assert!(tunnel.permits(ip.parse().unwrap()));
    }
    for ip in ["192.0.2.1", "fd02::1"] {
        assert!(!tunnel.permits(ip.parse().unwrap()));
    }
    tunnel.networks = vec!["0.0.0.0/0".parse().unwrap(), "::/0".parse().unwrap()];
    for ip in [
        "127.0.0.1",
        "::1",
        "0.0.0.0",
        "::",
        "::ffff:127.0.0.1",
        "::ffff:10.20.0.12",
        "224.0.0.1",
        "ff02::1",
        "255.255.255.255",
    ] {
        assert!(!tunnel.permits(ip.parse().unwrap()), "{ip}");
    }
    tunnel.networks.clear();
    assert!(!tunnel.permits("10.0.0.14".parse().unwrap()));
}

#[test]
fn ended_sessions_do_not_become_blocked_on_later_disconnect() {
    let tunnel = example();
    let route = authorize(Route::Ask, &tunnel, Some(19001), "Ended", "10.20.0.12", 22).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let grant = route.register(socket).unwrap();
    drop(grant);
    reconcile(tunnel.profile, None);
    assert!(route.check_target("10.20.0.12", 22).is_err());
    assert!(!sessions().iter().any(|s| s.profile == tunnel.profile));
}

#[test]
fn login_after_host_key_probe_wakes_the_idle_vpn_monitor() {
    let vpn = example();
    let route = authorize(Route::Ask, &vpn, Some(19661), "SSH", "10.20.0.12", 22).unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let tx = std::sync::Arc::new(tx);
    route.watch(&tx).unwrap();
    rx.try_recv().expect("start monitoring");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let open = || {
        route
            .register(std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap())
            .unwrap()
    };
    let probe = open();
    drop(probe);
    assert_eq!(route.session_state(), Some(State::Ended));
    // The host-key dialog can outlast the manager's idle timeout. The
    // dashboard no longer lists the probe, so a fresh wakeup is necessary.
    assert!(
        !sessions()
            .iter()
            .any(|s| s.ticket == route.ticket().unwrap())
    );
    while rx.try_recv().is_ok() {}
    let login = open();
    rx.try_recv()
        .expect("resume monitoring after the host-key prompt");
    let shared = open();
    assert!(
        rx.try_recv().is_err(),
        "attached tools should not cause extra polls"
    );
    reconcile(vpn.profile, None);
    assert!(matches!(route.session_state(), Some(State::Blocked(_))));
    drop((login, shared));
    stop_session(route.ticket().unwrap());
    assert!(route.watch(&tx).is_err());
    assert!(rx.try_recv().is_err());
}

#[test]
fn retry_clears_only_the_previous_failure_for_the_same_connection() {
    let tunnel = example();
    let attempt =
        |id| authorize(Route::Ask, &tunnel, Some(id), "Retry", "10.20.0.12", 3389).unwrap();
    attempt(19002).blocked("Failure".into());
    attempt(19003).blocked("Another failure".into());
    let retry = attempt(19002);
    let own = sessions()
        .into_iter()
        .filter(|s| s.profile == tunnel.profile)
        .collect::<Vec<_>>();
    assert_eq!(own.len(), 2);
    assert!(
        own.iter()
            .any(|s| s.connection == Some(19003) && matches!(s.state, State::Blocked(_)))
    );
    stop_session(retry.ticket().unwrap());
}

#[test]
fn a_tab_observes_only_the_exact_ticket_and_never_revives_it() {
    let left = example();
    let right = example();
    let connect =
        |t: &Tunnel| authorize(Route::Ask, t, Some(19660), "Office", "10.20.0.12", 22).unwrap();
    let a = connect(&left);
    let b = connect(&right);
    assert_eq!(Route::System.session_state(), None);
    assert_eq!(Route::Require(left.profile).session_state(), None);
    assert_eq!(a.session_state(), Some(State::Starting));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let open = |r: Route| {
        r.register(std::net::TcpStream::connect(listener.local_addr().unwrap()).unwrap())
            .unwrap()
    };
    let first = open(a);
    let second = open(b);
    assert_eq!(a.session_state(), Some(State::Connected));
    reconcile(left.profile, None);
    assert!(matches!(a.session_state(), Some(State::Blocked(_))));
    assert_eq!(b.session_state(), Some(State::Connected));
    drop(first);
    assert!(matches!(a.session_state(), Some(State::Blocked(_))));
    let retry = connect(&left);
    assert_eq!(a.session_state(), None);
    assert_eq!(retry.session_state(), Some(State::Starting));
    assert_eq!(b.session_state(), Some(State::Connected));
    drop(second);
    assert_eq!(b.session_state(), Some(State::Ended));
    stop_session(retry.ticket().unwrap());
    assert_eq!(retry.session_state(), None);
    stop_session(b.ticket().unwrap());
}

#[test]
fn reopening_a_session_needs_fresh_consent_under_the_original_rule() {
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let ask = Route::Ask.select(a, Uuid::new_v4()).unwrap();
    let pinned = Route::Require(a).select(a, Uuid::new_v4()).unwrap();
    assert_eq!(ask.for_reopen(ask).unwrap(), Route::Ask);
    assert_eq!(ask.for_reopen(Route::Ask).unwrap(), Route::Ask);
    assert_eq!(
        pinned.for_reopen(Route::Require(a)).unwrap(),
        Route::Require(a)
    );
    assert_eq!(
        Route::System.for_reopen(Route::System).unwrap(),
        Route::System
    );
    for next in [Route::System, Route::Ask, Route::Require(b)] {
        assert!(pinned.for_reopen(next).is_err());
    }
    assert!(ask.for_reopen(Route::System).is_err());
}
