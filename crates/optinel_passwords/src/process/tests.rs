use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

fn with_fixture(body: &str, action: impl FnOnce(&Path)) {
    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("fixture");
    fs::write(&program, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    action(&program);
}

fn work(cancel: &Cancel) -> Work<'_> {
    Work {
        cancel,
        limit: 32,
        provider: Provider::OnePassword,
        timeout: Duration::from_secs(2),
    }
}

#[test]
fn exact_output_no_shell_expansion_and_no_inherited_cli_session() {
    with_fixture(
        r#"
        set +u
        test -z "$OP_SERVICE_ACCOUNT_TOKEN$OP_SESSION" 2>/dev/null || exit 2
        test -z "$CARGO_MANIFEST_DIR" || exit 3
        test "$OP_CACHE" = false
        test "$#" = 1
        printf '  %s  ' "$1"
    "#,
        |program| {
            let bytes = run(program, &["space $HOME *"], work(&Cancel::default())).unwrap();
            assert_eq!(&**bytes, b"  space $HOME *  ");
        },
    );
}

#[test]
fn discards_cli_failure_text_and_partial_output() {
    with_fixture("echo sensitive; echo sensitive >&2; exit 1", |program| {
        let err = run(program, &[], work(&Cancel::default())).unwrap_err();
        assert_eq!(err, Error::Unavailable);
        assert!(!format!("{err:?} {err}").contains("sensitive"));
    });
}

#[test]
fn bounds_output_time_and_cancellation() {
    with_fixture("exec /usr/bin/yes", |program| {
        assert_eq!(
            run(program, &[], work(&Cancel::default())).unwrap_err(),
            Error::Invalid
        );
    });
    with_fixture("exec /bin/sleep 10", |program| {
        let cancel = Cancel::default();
        let started = std::time::Instant::now();
        let mut w = work(&cancel);
        w.timeout = Duration::from_millis(120);
        assert_eq!(run(program, &[], w).unwrap_err(), Error::Timeout);
        let token = cancel.clone();
        let callback = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            token.cancel();
        });
        assert_eq!(
            run(program, &[], work(&cancel)).unwrap_err(),
            Error::Cancelled
        );
        callback.join().unwrap();
        assert_eq!(
            run(program, &[], work(&cancel)).unwrap_err(),
            Error::Cancelled
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    });
}

#[test]
fn lastpass_only_uses_an_active_agent_and_strips_inherited_options() {
    with_fixture(
        r#"
        test -n "$XDG_CONFIG_HOME" && test -d "$XDG_CONFIG_HOME"
        test ! -e "$XDG_CONFIG_HOME/lpass/env"
        test ! -e "$XDG_CONFIG_HOME/lpass/alias.show"
        test "$LPASS_DISABLE_PINENTRY" = 1
        test "$LPASS_ASKPASS" = /usr/bin/false
        set +u
        test -z "$LPASS_HOME$LPASS_PINENTRY$LPASS_AGENT_DISABLE$CARGO_MANIFEST_DIR"
        test "$#" = 2 && test "$2" = --color=never
        if test "$1" = status;then printf ok;else printf private;exit 1;fi
        "#,
        |program| {
            let cancel = Cancel::default();
            let mut send = lastpass_request(program);
            assert_eq!(
                &**send(&["status", "--color=never"], 32, &cancel).unwrap(),
                b"ok"
            );
            assert_eq!(
                send(&["show", "--color=never"], 32, &cancel).unwrap_err(),
                Error::LastPassUnavailable
            );
            cancel.cancel();
            assert_eq!(
                send(&["status", "--color=never"], 32, &cancel).unwrap_err(),
                Error::Cancelled
            );
        },
    )
}
