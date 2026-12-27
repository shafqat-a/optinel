use optinel_vpn::{Auth, Kind, Profile, Store, Uuid};

fn example(name: &str) -> Profile {
    Profile {
        name: name.into(),
        kind: Kind::L2tp,
        gateway: "vpn.example.test".into(),
        username: "sample".into(),
        dns: "10.1.0.53".into(),
        networks: "10.0.0.0/8, fd01::/32".into(),
        ..Profile::default()
    }
}

#[test]
fn changed_gateway_invalidates_pending_credential_approval() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let mut selected = store.save(example("Office"), false).unwrap();
    let manager = optinel_vpn::Manager::new(store);
    selected.gateway = "previous.example.test".into();
    let error = manager
        .connect_selected(&selected, Default::default())
        .unwrap_err();
    assert!(error.to_string().contains("changed during approval"));
}

#[test]
fn profile_round_trip_rename_and_delete_keep_dependencies() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path());
    let first = store.save(example("Office"), false).unwrap();
    let copy = Store::new(dir.path()).list().unwrap().pop().unwrap();
    assert_eq!(copy, first);
    let mut rename = copy.clone();
    rename.name = "HQ".into();
    let saved = store.save(rename, true).unwrap();
    assert_eq!(first.id, saved.id);
    assert_eq!(first.revision, saved.revision);
    let mut network = saved.clone();
    network.gateway = "new.example.test".into();
    assert!(store.save(network.clone(), true).is_err());
    let new = store.save(network, false).unwrap();
    assert_ne!(new.revision, saved.revision);
    assert!(store.save(copy, false).is_err());
    assert!(store.save(example("hq"), false).is_err());
    assert!(store.remove(new.id, true, &[]).is_err());
    assert!(
        store
            .remove(new.id, false, &["Office RDP".into()])
            .unwrap_err()
            .to_string()
            .contains("Office RDP")
    );
    store.remove(new.id, false, &[]).unwrap();
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn profile_metadata_carries_only_keychain_references() {
    let mut p = example("A");
    p.auth = Auth::Keychain;
    assert!(p.validate().is_err());
    p.credential = Some(88);
    p.secondary = Some(89);
    p.validate().unwrap();
    let text = serde_json::to_string(&p).unwrap();
    for field in [
        "password",
        "secret",
        "private_key",
        "preshared_key",
        "ticket",
    ] {
        assert!(!text.contains(field));
    }
    assert_eq!(Kind::ALL.len(), 12);
    for invalid in ["10.0.0.1", "0.0.0.0/50", "", "not-a-host"] {
        p.networks = invalid.into();
        assert!(p.validate().is_err(), "{invalid}");
    }
    p.networks = "10.0.0.0/16".into();
    assert!(p.validate().is_err(), "DNS outside allowed routes");
    p.dns.clear();
    p.validate().unwrap();
    for invalid in [
        "bad\nhost",
        "https://user:password@example.test",
        "bad host",
        "--switch",
        "user@host",
        "host:0",
        "host:65536",
    ] {
        p.gateway = invalid.into();
        assert!(p.validate().is_err(), "{invalid}");
    }
}

#[test]
fn existing_system_link_must_have_a_nonempty_identity() {
    let mut p = example("Linked");
    p.external = Some(Uuid::nil());
    assert!(p.validate().is_err());
    p.external = Some(Uuid::new_v4());
    p.gateway.clear();
    p.validate().unwrap();
}

#[test]
fn openconnect_presets_allow_desktop_prompt_and_keychain_sign_in() {
    for kind in [
        Kind::AnyConnect,
        Kind::GlobalProtect,
        Kind::Pulse,
        Kind::Fortinet,
        Kind::OpenConnect,
    ] {
        let mut p = example("Remote");
        p.kind = kind;
        p.protocol = "fortinet".into();
        p.gateway = "vpn.example.test:10443".into();
        p.auth = Auth::Provider;
        p.username.clear();
        assert!(p.validate().is_ok());
        assert_eq!(p.primary_label(), None);
        p.auth = Auth::Ask;
        assert_eq!(p.primary_label(), Some("Password"));
        assert!(p.validate().is_err());
        p.username = "fixture".into();
        assert!(p.validate().is_ok());
        p.auth = Auth::Keychain;
        assert!(p.validate().is_err());
        p.credential = Some(35);
        assert!(p.validate().is_ok());
        p.auth = Auth::File;
        assert!(p.validate().is_err());
    }
}

#[test]
fn imported_secrets_are_not_reused_by_another_protocol() {
    let mut p = example("Office");
    p.kind = Kind::Fortinet;
    p.auth = Auth::Provider;
    p.imported = Some(optinel_vpn::Import {
        path: "old.conf".into(),
        digest: "fixture".into(),
        summary: "old".into(),
        password: false,
        key_password: false,
    });
    assert!(p.validate().is_err());
    p.imported = None;
    p.credential = Some(82);
    assert!(
        p.validate().is_err(),
        "a provider login must not read an old password"
    );
}

#[test]
fn managed_network_identities_are_bound_to_one_named_network() {
    let mut p = example("ZeroTier");
    p.kind = Kind::ZeroTier;
    p.auth = Auth::Provider;
    p.gateway = "8056c2e21c000001".into();
    p.identity = "aabbccdd02".into();
    assert!(p.validate().is_ok());
    p.identity = "not a node id".into();
    assert!(p.validate().is_err());
    p.identity.clear();
    p.kind = Kind::Tailscale;
    p.gateway = "my-work.example".into();
    assert!(p.validate().is_ok());
    p.gateway = "my-work.example:443".into();
    assert!(p.validate().is_err());
    p.external = Some(Uuid::new_v4());
    assert!(p.validate().is_err());
}

#[test]
fn only_offer_system_vpns_for_compatible_openconnect_presets() {
    let link = optinel_vpn::Link {
        uuid: Uuid::new_v4(),
        provider: "openconnect".into(),
        preset: Some(Kind::Fortinet),
        name: "Corporate VPN".into(),
    };
    assert!(link.supports(Kind::OpenConnect));
    assert!(link.supports(Kind::Fortinet));
    for kind in [
        Kind::AnyConnect,
        Kind::GlobalProtect,
        Kind::Pulse,
        Kind::L2tp,
    ] {
        assert!(!link.supports(kind));
    }
}
