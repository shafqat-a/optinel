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
