use super::*;
use crate::Provider;

const VERSION: &str = "LastPass CLI v1.6.2\n";
const STATUS: &str = "Logged in as demo@example.org.\n";
const ID: &str = "123";
fn link(mode: Mode) -> Link {
    Provider::LastPass
        .link("Demo@example.org", ID, mode)
        .unwrap()
}
fn bytes(s: &str) -> Result<Zeroizing<Vec<u8>>, Error> {
    Ok(Zeroizing::new(s.as_bytes().to_vec()))
}

#[test]
fn browse_only_uses_ids_and_names_and_pins_the_cli_account() {
    let mut calls = Vec::new();
    let (email, items) = browse_with("", &Cancel::default(), &mut |args, _, _| {
        calls.push(args.join(" "));
        match args[0] {
            "--version" => bytes(VERSION),
            "status" => bytes(STATUS),
            "ls" => {
                assert_eq!(
                    args,
                    ["ls", "--sync=now", "--color=never", "--format=%ai\t%an\x1e"]
                );
                bytes("2\tZulu\x1e\n123\tDemo 🔒\x1e\n124\tDemo 🔒\x1e\n9\t\x1e\n")
            }
            _ => panic!("unexpected CLI request"),
        }
    })
    .unwrap();
    assert_eq!(email, "demo@example.org");
    assert_eq!(
        items.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
        ["123", "124", "2"]
    );
    assert_eq!(items[0].title, "Demo 🔒");
    assert_eq!(calls.len(), 4);
}

#[test]
fn one_scoped_read_produces_only_the_requested_fields() {
    for (mode, full, both) in [
        (Mode::Login, true, true),
        (Mode::Login, false, false),
        (Mode::Password, true, false),
    ] {
        let mut calls = 0;
        let result = read_with(
            (&link(mode), full),
            &Cancel::default(),
            &mut |args, _, _| {
                calls += 1;
                match args[0] {
                    "--version" => bytes(VERSION),
                    "status" => bytes(STATUS),
                    "show" => {
                        let expected = if both {
                            "--format=\x1e%au\x1f%ap\x1e"
                        } else {
                            "--format=\x1e%ap\x1e"
                        };
                        assert_eq!(
                            args,
                            [
                                "show",
                                "--sync=now",
                                "--color=always",
                                "--title-format=%ai",
                                expected,
                                ID
                            ]
                        );
                        let user = if both { "demo\x1f" } else { "" };
                        let field = format!("\x1e{user}  pa$$%word  \x1e\n");
                        bytes(&format!("123\n{field}{field}"))
                    }
                    _ => panic!("unexpected command"),
                }
            },
        )
        .unwrap();
        assert_eq!(calls, 4);
        assert_eq!(result.username.is_some(), both);
        if both {
            assert_eq!(result.username.unwrap().as_str(), "demo")
        }
        assert_eq!(result.secret.as_str(), "  pa$$%word  ");
    }
}

#[test]
fn signed_out_old_cli_cancelled_and_wrong_account_never_read() {
    for (version, status, want) in [
        ("LastPass CLI v1.6.1\n", STATUS, Error::LastPassMissing),
        ("LastPass CLI v1.6.2-beta\n", STATUS, Error::LastPassMissing),
        (VERSION, "Not logged in.\n", Error::LastPassLocked),
        (
            VERSION,
            "Logged in as someone@example.org.\n",
            Error::LastPassMismatch,
        ),
    ] {
        let result = read_with(
            (&link(Mode::Login), true),
            &Cancel::default(),
            &mut |args, _, _| match args[0] {
                "--version" => bytes(version),
                "status" => bytes(status),
                _ => panic!("must not read a field"),
            },
        );
        assert_eq!(result.err(), Some(want));
    }
    let cancel = Cancel::default();
    cancel.cancel();
    assert_eq!(
        browse_with("", &cancel, &mut |_, _, _| panic!("cancelled")).err(),
        Some(Error::Cancelled)
    );
}

#[test]
fn reject_name_fallback_single_bad_record_or_inconsistent_fields() {
    for result in [
        "124\n\x1edemo\x1fvalue\x1e\n",
        "Multiple matches found.\n123\n124\n",
        "123\n",
        "123\n\x1edemo\x1f\x1e\n",
        "123\n\x1edemo\x1fvalue\x1e\n\x1edemo\x1fother\x1e\n",
        "123\n\x1edemo\x1fvalue\x1fextra\x1e\n",
        "123\n\x1e\x1fvalue\x1e\n",
        "123\n\x1edemo\x1fvalue\nmore\x1e\n",
        "123\n\x1edemo\x1fvalue\x1e",
    ] {
        let err = decode_read(result.as_bytes(), ID, true)
            .err()
            .expect("unsafe response");
        assert!(!err.to_string().contains("value"));
    }
    for metadata in [
        "1\tname\n2\tinjected\x1e\n",
        "abc\tname\x1e\n",
        "1\ta\x1e\n1\tb\x1e\n",
        "123\tbad\u{202e}\x1e\n",
    ] {
        assert!(parse_list(metadata.as_bytes()).is_err());
    }
}

#[test]
fn switched_account_or_cancellation_discards_a_successful_read() {
    for switched in [true, false] {
        let cancel = Cancel::default();
        let mut read = false;
        let result = read_with(
            (&link(Mode::Password), true),
            &cancel,
            &mut |args, _, _| match args[0] {
                "--version" => bytes(VERSION),
                "status" if !read => bytes(STATUS),
                "show" => {
                    read = true;
                    if !switched {
                        cancel.cancel()
                    };
                    bytes("123\n\x1etest\x1e\n")
                }
                "status" if switched => bytes("Logged in as someone@example.org.\n"),
                _ => panic!("unexpected extra read"),
            },
        );
        assert_eq!(
            result.err(),
            Some(if switched {
                Error::LastPassMismatch
            } else {
                Error::Cancelled
            })
        );
    }
}
