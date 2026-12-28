use super::*;

#[test]
fn only_valid_local_settings_can_roundtrip() {
    let link = Link::new(
        "personal.1password.com",
        "op://site/rack/sign in",
        Mode::Login,
    )
    .unwrap();
    let encoded = link.encode_for_encryption().unwrap();
    assert!(Link::decode(&encoded).unwrap() == link);
    assert!(Link::decode(&encoded.replace("op://", "other://")).is_err());
    for bad in ["--help", "work;echo", "a:b", "https://example.org", "bad\n"] {
        assert!(Link::new(bad, link.reference(), Mode::Password).is_err());
    }
}

#[test]
fn chooses_stable_ids_for_titles_with_unsupported_characters() {
    let vault = Vault {
        id: "v".into(),
        name: "A/B".into(),
    };
    let item = Item {
        id: "x".into(),
        title: "DB 🙂".into(),
        category: "SSH_KEY".into(),
    };
    let link = item.link("", &vault).unwrap();
    assert_eq!(link.reference(), "op://v/x/private key");
    assert_eq!(link.mode(), Mode::SshKey);
}

#[test]
fn accepts_fields_including_sections_spaces_and_ids() {
    for input in [
        "op://Work/Router/password",
        "op://A B/West 1/SSH/login.name",
        "op://a0/b-c/foo_bar",
    ] {
        assert!(valid_reference(input), "{input}");
    }
}

#[test]
fn rejects_commands_ambiguous_paths_and_queries() {
    for input in [
        "",
        "password",
        "https://vault/item/key",
        "op://vault/id",
        "op:////key",
        "op://a/b/c/d/e",
        "op://a/../b",
        "op://a/b/?foo",
        "op://a/b/p?attribute=otp",
        "op://a/b/$HOME",
        "op://a/\n/reset",
        "op://a/b/#x",
        "op://a/b/key ",
        "op://a/b/p%20",
        "op://a/b/key\u{0}",
        "op://a/b/;x",
        "op://a/b/key\n",
        &format!("op://a/b/{}", "y".repeat(3000)),
    ] {
        assert!(!valid_reference(input), "{input}");
    }
}

#[test]
fn lastpass_links_are_bound_to_an_account_and_a_numeric_item_id() {
    let json = r#"{"provider":"lastpass","account":"test@example.org","reference":"01234","mode":"login"}"#;
    let link = Link::decode(json).expect("LastPass login");
    assert_eq!(link.reference(), "01234");
    assert_eq!(link.account(), "test@example.org");
    assert_eq!(link.mode(), Mode::Login);
    let encoded = link.encode_for_encryption().unwrap();
    assert!(Link::decode(&encoded).unwrap() == link);
    for id in [
        "",
        "0",
        "00",
        "--password",
        "1/9",
        "١",
        "123ABC",
        "123\t",
        "server",
        "op://a/b/password",
        "123456789012345678901",
    ] {
        assert!(Link::decode(&json.replace("01234", id)).is_err(), "{id}");
    }
    for account in [
        "",
        "test",
        "@example.org",
        "test@",
        "one@two@three",
        "test x@example.org",
    ] {
        assert!(Link::decode(&json.replace("test@example.org", account)).is_err());
    }
    assert!(Link::decode(&json.replace("login", "ssh_key")).is_err());
    assert!(Link::decode(&json.replace("lastpass", "other")).is_err());
    assert!(Link::decode(&json.replace("lastpass", "onepassword")).is_err());
}

#[test]
fn original_encrypted_onepassword_payloads_still_round_trip() {
    let json = r#"{"account":"","reference":"op://v/i/password","mode":"password"}"#;
    assert_eq!(
        Link::decode(json).unwrap().encode_for_encryption().unwrap(),
        json
    );
}
