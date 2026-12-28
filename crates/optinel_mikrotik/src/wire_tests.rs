use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn lengths_round_trip_all_routeros_prefix_widths() {
    for (count, expected) in [
        (0, &[0][..]),
        (127, &[127]),
        (128, &[0x80, 0x80]),
        (16383, &[0xbf, 0xff]),
        (16384, &[0xc0, 0x40, 0]),
        (2097152, &[0xe0, 0x20, 0, 0]),
        (268435456, &[0xf0, 0x10, 0, 0, 0]),
        (u32::MAX, &[0xf0, 0xff, 0xff, 0xff, 0xff]),
    ] {
        assert_eq!(api::prefix(count), expected);
        let mut data = expected;
        assert_eq!(api::length(&mut data).await.unwrap(), count);
        assert!(data.is_empty());
    }
    for bad in [&[0xf8][..], &[0xf1], &[0xff], &[0x80], &[0xc0, 0]] {
        assert!(api::length(&mut &bad[..]).await.is_err());
    }
}

#[tokio::test]
async fn fragmented_words_are_decoded_and_malformed_replies_are_rejected() {
    let (mut tx, mut rx) = tokio::io::duplex(5);
    let input = b"\x03!re\x07=.id=*a\x0b=name=a=b=c\0\x06!empty\0\x05!done\0";
    tokio::spawn(async move {
        for &b in input {
            tx.write_u8(b).await.unwrap();
        }
    });
    let rows = api::reply(&mut rx, Some(Section::Interfaces))
        .await
        .unwrap();
    assert_eq!(rows[0].get("name"), "a=b=c");
    for data in [
        &b"\x05!trap\x10=message=private\0\x05!done\0"[..],
        b"\x06!fatal\0",
        b"\x03!re\0",
        b"\x04!bad\0",
        b"\xf0\xff\xff\xff\xff",
    ] {
        let error = api::reply(&mut &data[..], Some(Section::Interfaces))
            .await
            .err()
            .expect("invalid");
        assert!(!error.to_string().contains("private"));
    }
}

#[tokio::test]
async fn modern_api_login_uses_an_authenticated_sentence_and_requires_done() {
    let (mut a, mut b) = tokio::io::duplex(256);
    let reply = tokio::spawn(async move {
        let mut buf = [0u8; 34];
        b.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf[..], b"\x06/login\x0a=name=unit\x0e=password=demo\0");
        b.write_all(b"\x05!done\0").await.unwrap();
    });
    api::login(&mut a, "unit", "demo").await.unwrap();
    reply.await.unwrap();
    let mut challenge = &b"\x05!done\x06=ret=x\0"[..];
    assert!(api::reply(&mut challenge, None).await.is_err());
}

#[test]
fn http_auth_is_sensitive_redirects_and_server_errors_do_not_leak() {
    let p = Profile::new("2001:db8::1", "user").unwrap();
    let list = Command::list(Section::Addresses);
    let req = rest::request(&p, "dummy", &list).unwrap();
    assert_eq!(req.headers()["host"], "[2001:db8::1]:443");
    assert!(req.headers()["authorization"].is_sensitive());
    assert_eq!(req.headers()["authorization"], "Basic dXNlcjpkdW1teQ==");
    assert!(!format!("{req:?}").contains("dXNlcjpkdW1teQ=="));
    assert_eq!(req.uri().to_string(), list.path());
    assert_eq!(rest::status(401), Err(Error::Login));
    for status in [301, 302, 303, 307, 308, 400, 403, 404, 429, 500] {
        assert!(rest::status(status).is_err());
    }
}

#[tokio::test]
async fn a_profile_can_never_fall_back_to_a_different_route() {
    let mut p = Profile::new("router.local", "unit").unwrap();
    p.vpn = Some(uuid::Uuid::new_v4());
    let session = Client::new(
        p,
        zeroize::Zeroizing::new("dummy".into()),
        optinel_vpn::Route::System,
    )
    .await;
    assert!(matches!(session, Err(Error::Route)));
}

#[test]
fn reply_budget_and_duplicate_record_properties_are_enforced() {
    let bad = format!(r#"{{"name":"{}"}}"#, "x".repeat(MAX_WORD + 1));
    let too_many = format!("[{}]", vec!["{}"; MAX_ROWS + 1].join(","));
    for data in [r#"{"name":"x","name":"y"}"#, &bad, &too_many] {
        assert!(rest::parse(Section::Identity, data.as_bytes()).is_err());
    }
}

#[test]
fn an_unpolled_connection_releases_its_vpn_ticket_on_cancel() {
    use optinel_vpn::{Route, Tunnel, Uuid, authorize};
    let mut p = Profile::new("192.0.2.1", "admin").unwrap();
    let id = Uuid::new_v4();
    p.vpn = Some(id);
    let t = Tunnel {
        profile: id,
        activation: "demo".into(),
        interface: "test".into(),
        index: 1,
        networks: vec!["192.0.2.0/24".parse().unwrap()],
        dns: vec![],
    };
    let route = authorize(Route::Require(id), &t, None, "Tunnel", &p.host, p.port).unwrap();
    let request = Client::new(p, zeroize::Zeroizing::new("demo".to_owned()), route);
    assert!(route.session_state().is_some());
    drop(request);
    assert!(route.session_state().is_none());
}

#[test]
fn traffic_and_address_column_sorting_is_total_and_numeric() {
    let mut data = [
        "19",
        "2",
        "100 bytes",
        "192.168.1.122/24",
        "192.168.1.19/24",
        "-",
        "100",
    ];
    data.sort_by(|a, b| columns::compare(a, b));
    assert_eq!(
        data,
        [
            "2",
            "19",
            "100",
            "192.168.1.19/24",
            "192.168.1.122/24",
            "-",
            "100 bytes"
        ]
    );
}

#[test]
fn a_saved_required_vpn_is_locked_until_the_profile_is_explicitly_resaved() {
    let mut saved = Profile::new("demo.example", "operator").unwrap();
    saved.vpn = Some(uuid::Uuid::new_v4());
    assert!(saved.allows_route(saved.vpn));
    assert!(!saved.allows_route(None));
    assert!(!saved.allows_route(Some(uuid::Uuid::new_v4())));
    saved.vpn = None;
    assert!(saved.allows_route(Some(uuid::Uuid::new_v4())));
}
