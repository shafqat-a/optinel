use super::*;

fn using(link: &Link, with_username: bool) -> (Vec<Vec<String>>, Resolved) {
    let mut requests = Vec::new();
    let mut run = |args: &[&str], _: usize, _: &Cancel| {
        requests.push(args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let data = match args[2] {
            "op://Work/A/username" => "jane",
            value if value.ends_with("?ssh-format=openssh") => {
                use ssh_key::{
                    Algorithm, LineEnding, PrivateKey, getrandom::SysRng, rand_core::UnwrapErr,
                };
                let key = PrivateKey::random(&mut UnwrapErr(SysRng), Algorithm::Ed25519).unwrap();
                let pem = key.to_openssh(LineEnding::LF).unwrap();
                return Ok(Zeroizing::new(pem.as_bytes().to_vec()));
            }
            _ => "  spaced test value  ",
        };
        Ok(Zeroizing::new(data.as_bytes().to_vec()))
    };
    let result = read_with((link, with_username), &Cancel::default(), &mut run).unwrap();
    (requests, result)
}

#[test]
fn login_requests_only_two_fields_from_same_item() {
    let link = Link::new("team.1password.com", "op://Work/A/custom/set", Mode::Login).unwrap();
    let (calls, result) = using(&link, true);
    assert_eq!(
        calls,
        [
            [
                "read",
                "--no-newline",
                "op://Work/A/username",
                "--account",
                "team.1password.com"
            ],
            [
                "read",
                "--no-newline",
                "op://Work/A/custom/set",
                "--account",
                "team.1password.com"
            ],
        ]
    );
    assert_eq!(&**result.username.unwrap(), "jane");
    assert_eq!(&*result.secret, "  spaced test value  ");
}

#[test]
fn vpn_or_manual_username_never_reads_username() {
    for (mode, resolve_username) in [(Mode::Login, false), (Mode::Password, true)] {
        let link = Link::new("", "op://Work/A/password", mode).unwrap();
        let (calls, result) = using(&link, resolve_username);
        assert_eq!(calls, [["read", "--no-newline", "op://Work/A/password"]]);
        assert!(result.username.is_none());
    }
}

#[test]
fn ssh_key_only_requests_openssh_and_cannot_be_used_as_a_password() {
    let link = Link::new("", "op://Work/A/private key", Mode::SshKey).unwrap();
    let (calls, result) = using(&link, true);
    assert_eq!(
        calls,
        [[
            "read",
            "--no-newline",
            "op://Work/A/private key?ssh-format=openssh"
        ]]
    );
    assert!(result.secret.ends_with("KEY-----\n"));
    assert!(
        read_with(
            (&link, false),
            &Cancel::default(),
            &mut |_, _, _| unreachable!()
        )
        .is_err()
    );
}

#[test]
fn fails_closed_on_malformed_and_multiline_values() {
    for (mode, bytes) in [
        (Mode::Login, b" \n".to_vec()),
        (Mode::Password, Vec::new()),
        (Mode::Password, vec![0xff]),
        (Mode::Password, b"one\rtwo".to_vec()),
        (Mode::Password, vec![0]),
        (Mode::SshKey, b"some text".to_vec()),
        (
            Mode::SshKey,
            b"-----BEGIN OPENSSH PRIVATE KEY-----\ninvalid\n-----END OPENSSH PRIVATE KEY-----"
                .to_vec(),
        ),
    ] {
        let link = Link::new("", "op://work/x/field", mode).unwrap();
        assert!(
            read_with((&link, true), &Cancel::default(), &mut |_, _, _| Ok(
                Zeroizing::new(bytes.clone())
            ))
            .is_err()
        );
    }
}

#[test]
fn lists_metadata_only_and_rejects_malformed_identifiers() {
    let vaults = parse_vaults(br#"[{"id":"A","name":"Test Vault"}]"#).unwrap();
    assert_eq!(vaults[0].id, "A");
    let items = parse_items(
        br#"[{"id":"B","title":"Stage","category":"LOGIN","urls":[{"href":"redacted"}]}]"#,
    )
    .unwrap();
    assert_eq!(items[0].title, "Stage");
    assert!(parse_vaults(br#"[{"id":"--flag","name":"Test"}]"#).is_err());
    assert!(parse_items(br#"[{"id":"A/b","title":"Test","category":"LOGIN"}]"#).is_err());
    assert!(parse_items(br#"[{"id":"a","title":"bad\nname","category":"LOGIN"}]"#).is_err());
}

#[test]
fn labels_do_not_change_the_surrounding_approval_text() {
    for control in [
        '\u{061c}', '\u{200f}', '\u{2028}', '\u{202e}', '\u{2066}', '\n',
    ] {
        assert!(!valid_label(&format!("Work{control}Example")));
    }
    assert!(valid_label("কাজের পাসওয়ার্ড"));
    assert!(valid_label("工程机房 1"));
    assert!(valid_label("خادم المكتب"));
}
