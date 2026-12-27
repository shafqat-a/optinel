#![cfg(target_os = "linux")]

use optinel_vpn::{Route, State, Stream, Tunnel, Uuid, authorize, connect, reconcile, sessions};
use std::{net::IpAddr, path::Path, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::timeout,
};

fn vpn(index: usize) -> Tunnel {
    let interface = format!("navtest{index}");
    let path = Path::new("/sys/class/net").join(&interface).join("ifindex");
    Tunnel {
        profile: Uuid::new_v4(),
        activation: format!("active/{index}"),
        index: std::fs::read_to_string(path)
            .unwrap()
            .trim()
            .parse()
            .unwrap(),
        interface,
        dns: vec!["10.20.0.12".parse().unwrap()],
        networks: vec![
            "10.20.0.12/32".parse().unwrap(),
            "fd42::12/128".parse().unwrap(),
        ],
    }
}

async fn probe(stream: &mut Stream, expected: u8) {
    stream.write_all(b"?").await.unwrap();
    let received = timeout(Duration::from_secs(3), stream.read_u8())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(received, expected);
}

async fn check_copies(tunnel: &Tunnel, route: Route, original: &mut Stream) {
    // Duplicate and split from the same saved SSH tab. Ending a copy must
    // leave both the first transport and its route authorization usable.
    let host = "server.test.invalid";
    let rule = route.for_reopen(Route::Ask).unwrap();
    assert!(connect(rule, host, 22).await.is_err());
    let copy = authorize(rule, tunnel, Some(3), "Endpoint", host, 22).unwrap();
    assert_ne!(copy.ticket(), route.ticket());
    let mut second = connect(copy, host, 22).await.unwrap();
    probe(&mut second, 3).await;
    optinel_vpn::stop_session(copy.ticket().unwrap());
    assert!(
        timeout(Duration::from_secs(2), second.read_u8())
            .await
            .unwrap()
            .is_err()
    );
    assert!(connect(copy, host, 22).await.is_err());
    assert_eq!(route.session_state(), Some(State::Connected));
    probe(original, 3).await;
}

#[tokio::test]
#[ignore = "Run scripts/test-vpn-routing.sh inside an isolated network namespace"]
async fn same_private_address_isolated_over_three_wireguard_tunnels() {
    let mut open = vec![];
    for index in 1..=3 {
        let tunnel = vpn(index);
        let rule = if index == 1 {
            Route::Require(tunnel.profile)
        } else {
            Route::Ask
        };
        let target = if index == 3 {
            "server.test.invalid"
        } else {
            "10.20.0.12"
        };
        let port = if index == 3 { 22 } else { 3389 };
        let route = authorize(rule, &tunnel, Some(index as i64), "Endpoint", target, port).unwrap();
        let mut stream = connect(route, target, port).await.unwrap();
        probe(&mut stream, index as u8).await;
        let route6 = authorize(rule, &tunnel, Some(index as i64), "IPv6", "fd42::12", 22).unwrap();
        let mut six = connect(route6, "fd42::12", 22).await.unwrap();
        probe(&mut six, index as u8).await;
        let dns = tunnel.addresses("server.test.invalid").await.unwrap();
        assert!(dns.contains(&"10.20.0.12".parse::<IpAddr>().unwrap()));
        assert!(dns.contains(&"fd42::12".parse::<IpAddr>().unwrap()));
        open.push((tunnel, route, stream, six));
    }
    let (third, third_route, original, _) = &mut open[2];
    check_copies(third, *third_route, original).await;
    let root = std::env::var("OPTINEL_VPN_TEST").unwrap();
    std::fs::write(format!("{root}/actions"), "drop\n").unwrap();
    std::fs::read_to_string(format!("{root}/acks")).unwrap();
    let (lost, route, stream, six) = &mut open[0];
    assert!(lost.verify().is_err());
    assert!(connect(*route, "10.20.0.12", 3389).await.is_err());
    reconcile(lost.profile, None);
    for socket in [stream, six] {
        let result = timeout(Duration::from_secs(2), socket.read_u8())
            .await
            .unwrap();
        assert!(result.is_err());
    }
    assert!(
        sessions()
            .iter()
            .filter(|s| s.profile == lost.profile)
            .all(|s| matches!(s.state, State::Blocked(_)))
    );
    for (idx, (_, _, other, other6)) in open.iter_mut().enumerate().skip(1) {
        probe(other, idx as u8 + 1).await;
        probe(other6, idx as u8 + 1).await;
    }
}
