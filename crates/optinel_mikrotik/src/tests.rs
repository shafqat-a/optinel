mod table;
use super::*;

#[test]
fn endpoints_accept_only_one_explicit_host() {
    for valid in [
        "192.168.88.1",
        "branch-office.local",
        "2001:db8::7",
        "[fe80::1]",
    ] {
        let p = Profile::new(valid, "operator").unwrap();
        assert_eq!(p.port, 443);
        assert_eq!(p.protocol, Protocol::Rest);
    }
    for bad in [
        "",
        "-v",
        "router/auth",
        "https://r",
        "user@r",
        "r:443",
        "r\\path",
        "r?key=1",
        "r\r\nHost:r",
        "123.456",
        "a..b",
        "999.999.0.1",
        "[abc]",
        "r#",
        "::",
        "0.0.0.0",
    ] {
        assert!(Profile::new(bad, "test").is_err(), "accepted {bad}");
    }
    assert!(Profile::new("router", "operator:pass").is_err());
    assert!(Profile::new("router", "").is_err());
}

#[test]
fn handoff_uses_only_address_and_refuses_required_vpn() {
    let mut router = Profile::new("2001:db8::1", "operator").unwrap();
    assert_eq!(router.winbox_address().unwrap(), "[2001:db8::1]:8291");
    router.vpn = Some(uuid::Uuid::new_v4());
    assert!(router.winbox_address().is_err());
}

#[test]
fn default_service_ports_are_distinct() {
    assert_eq!(Protocol::Rest.port(), 443);
    assert_eq!(Protocol::ApiSsl.port(), 8729);
    let mut router = Profile::new("router.local", "operator").unwrap();
    router.port = 0;
    assert!(router.validate().is_err());
}

fn printer(section: Section, json: &str) -> Row {
    rest::parse(section, json.as_bytes()).unwrap().remove(0)
}

#[test]
fn only_requested_fields_survive_and_scalar_types_are_normalized() {
    let json = r#"[{".id":"*f","running":true,"mtu":1500,"name":"wan","password":"discard","secret":"hidden"}]"#;
    let row = printer(Section::Interfaces, json);
    assert_eq!(row.get("name"), "wan");
    assert_eq!(row.get("password"), "");
    assert_eq!(row.get("mtu"), "1500");
    assert!(row.flag("running"));
    assert!(!row.flag("disabled"));
    assert_eq!(
        printer(Section::Identity, r#"{"name":"Branch A"}"#).get("name"),
        "Branch A"
    );
    for bad in [
        "false",
        "null",
        "[1]",
        "garbage",
        r#"[{"error":"auth"}]"#,
        r#"{"name":{"secret":"x"}}"#,
    ] {
        assert!(rest::parse(Section::Identity, bad.as_bytes()).is_err());
    }
}

#[test]
fn list_and_identity_operations_match_both_routeros_services() {
    let list = Command::list(Section::Addresses);
    assert_eq!(list.api_words()[0], "/ip/address/print");
    assert!(list.api_words()[1].starts_with("=.proplist=.id,address,"));
    assert!(
        list.path()
            .starts_with("/rest/ip/address?.proplist=.id,address,")
    );
    let row = printer(Section::Identity, r#"{"name":"Remote"}"#);
    let change = Change::new(
        Section::Identity,
        Action::Edit,
        Some(&row),
        &[("name", "Branch 4")],
    )
    .unwrap();
    assert_eq!(change.command().path(), "/rest/system/identity/set");
    assert_eq!(change.command().method(), "POST");
    assert_eq!(
        change.command().api_words(),
        ["/system/identity/set", "=name=Branch 4"]
    );
    assert!(change.matches(&[row]));
    assert!(!change.matches(&[printer(
        Section::Identity,
        r#"{"name":"Someone changed this"}"#
    )]));
}

fn address_change(action: Action, row: Option<&Row>, address: &str) -> Result<Change> {
    Change::new(
        Section::Addresses,
        action,
        row,
        &[
            ("address", address),
            ("interface", "ether2"),
            ("comment", ""),
        ],
    )
}

#[test]
fn static_address_changes_have_specific_paths_and_preconditions() {
    let original = printer(
        Section::Addresses,
        r#"{".id":"*2A","address":"10.1.0.7/24","interface":"ether2"}"#,
    );
    let add = address_change(Action::Add, None, "10.1.0.8/24").unwrap();
    assert_eq!(add.command().method(), "PUT");
    assert_eq!(add.command().path(), "/rest/ip/address");
    assert_eq!(add.command().api_words()[0], "/ip/address/add");
    let edit = address_change(Action::Edit, Some(&original), "10.1.0.8/24").unwrap();
    assert_eq!(edit.command().method(), "PATCH");
    assert_eq!(edit.command().path(), "/rest/ip/address/*2A");
    assert_eq!(
        edit.command().api_words(),
        ["/ip/address/set", "=.id=*2A", "=address=10.1.0.8/24"]
    );
    let delete = Change::new(Section::Addresses, Action::Remove, Some(&original), &[]).unwrap();
    assert_eq!(delete.command().method(), "DELETE");
    assert_eq!(
        delete.command().api_words(),
        ["/ip/address/remove", "=.id=*2A"]
    );
    assert!(delete.matches(&[original]));
    assert!(!delete.matches(&[]));
    assert!(!delete.matches(&[printer(
        Section::Addresses,
        r#"{".id":"*2A","address":"10.1.0.4/24","interface":"ether2"}"#
    )]));
}

#[test]
fn no_freeform_commands_bad_ids_or_dynamic_writes() {
    for id in ["*1/../a", "x", "1", "*", "*1?", "*1,2", "*1\n"] {
        let row = printer(
            Section::Addresses,
            &serde_json::json!({".id":id,"address":"10.1.0.7/24"}).to_string(),
        );
        assert!(Change::new(Section::Addresses, Action::Remove, Some(&row), &[]).is_err());
    }
    let dynamic = printer(
        Section::Addresses,
        r#"{".id":"*4","address":"10.1.0.7/24","dynamic":"true"}"#,
    );
    assert!(Change::new(Section::Addresses, Action::Remove, Some(&dynamic), &[]).is_err());
    assert!(Change::new(Section::Addresses, Action::Add, None, &[("script", "bad")]).is_err());
    for bad in [
        "localhost",
        "10.0.0.1/33",
        "0.0.0.0/-1",
        "10.0.0.1",
        "10.0.0.1/24\n",
    ] {
        assert!(address_change(Action::Add, None, bad).is_err());
    }
    assert!(Change::new(Section::Resources, Action::Add, None, &[]).is_err());
}

#[test]
fn static_interface_can_be_paused_without_changing_other_data() {
    let json = r#"{".id":"*3","name":"ether1","running":"true","disabled":"false","rx-byte":"11"}"#;
    let row = printer(Section::Interfaces, json);
    let change = Change::new(Section::Interfaces, Action::Disable, Some(&row), &[]).unwrap();
    assert_eq!(
        change.command().api_words(),
        ["/interface/set", "=.id=*3", "=disabled=true"]
    );
    assert!(change.matches(&[printer(Section::Interfaces, &json.replace("11", "22"))]));
    assert!(!change.matches(&[printer(
        Section::Interfaces,
        &json.replace("ether1", "ether2")
    )]));
    assert!(Change::new(Section::Interfaces, Action::Enable, Some(&row), &[]).is_err());
    assert!(Change::new(Section::Interfaces, Action::Remove, Some(&row), &[]).is_err());
}

#[test]
fn tour_edit_and_remove_are_local_and_honor_the_real_preconditions() {
    let mut rows = vec![printer(
        Section::Addresses,
        r#"{".id":"*1","address":"192.0.2.9/24","interface":"ether2"}"#,
    )];
    let edit = address_change(Action::Edit, Some(&rows[0]), "192.0.2.8/24").unwrap();
    edit.preview(&mut rows).unwrap();
    assert_eq!(rows[0].get("address"), "192.0.2.8/24");
    assert_eq!(edit.preview(&mut rows), Err(Error::Stale));
    let add = address_change(Action::Add, None, "192.0.2.7/24").unwrap();
    add.preview(&mut rows).unwrap();
    assert_ne!(rows[0].get(".id"), rows[1].get(".id"));
    let disable = Change::new(Section::Addresses, Action::Disable, Some(&rows[1]), &[]).unwrap();
    disable.preview(&mut rows).unwrap();
    assert!(rows[1].flag("disabled"));
    Change::new(Section::Addresses, Action::Remove, Some(&rows[0]), &[])
        .unwrap()
        .preview(&mut rows)
        .unwrap();
    assert_eq!(rows.len(), 1);
}

#[test]
fn editable_keys_are_an_allowlist_for_each_menu() {
    let json = r#"{".id":"*2","name":"ether2","type":"ether","mtu":"1500"}"#;
    let r = printer(Section::Interfaces, json);
    let vals = [("name", "Office"), ("mtu", "1492"), ("comment", "staff")];
    let edit = Change::new(Section::Interfaces, Action::Edit, Some(&r), &vals).unwrap();
    assert_eq!(edit.command().values["name"], "Office");
    assert!(
        Change::new(
            Section::Interfaces,
            Action::Edit,
            Some(&r),
            &[("name", "Office"), ("mtu", "5"), ("comment", "")]
        )
        .is_err()
    );
    for &menu in Section::ALL {
        assert!(
            menu.editable()
                .iter()
                .all(|name| menu.columns().any(|key| key == *name))
        );
    }
}
