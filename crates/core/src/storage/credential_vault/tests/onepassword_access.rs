use crate::storage::{
    CredentialReference, CredentialRepository, OnePasswordAccess, RemoteDesktopParams,
    RemoteDesktopProtocol, SshAuthMethod, StoredConnection,
};
use optinel_1password::{Link, Mode, Resolved};
use super::{test_repository, with_master_key, resolver_tests::ssh_params};
use zeroize::Zeroizing;

const PROBE: &str = "deliberate volatile test value";
const USER: &str = "transient-user";

fn add(repo: &CredentialRepository, mode: Mode) -> CredentialReference {
    let link = Link::new("", "op://Dev/Host/field", mode).unwrap();
    let id = repo.save_onepassword(None, "Lab", &link).unwrap();
    CredentialReference {
        credential_id: id,
        credential_cloud_id: repo.get_summary(id).unwrap().unwrap().cloud_id,
        username: mode == Mode::Login,
        password: mode != Mode::SshKey,
        private_key: mode == Mode::SshKey,
        passphrase: false,
    }
}

fn access(repo: &CredentialRepository, reference: &CredentialReference) -> OnePasswordAccess {
    let link = repo
        .onepassword_link(reference.credential_id)
        .unwrap()
        .unwrap();
    let mode = link.link.mode();
    OnePasswordAccess {
        link,
        values: Resolved {
            mode,
            username: (mode == Mode::Login).then(|| Zeroizing::new(USER.into())),
            secret: Zeroizing::new(PROBE.into()),
        },
    }
}

fn assert_private(connection: &StoredConnection) {
    let encoded = serde_json::to_string(connection).unwrap();
    for data in [
        encoded,
        format!("{connection:?}"),
        connection.params_for_storage(),
        connection.try_encrypt_params().unwrap(),
    ] {
        assert!(!data.contains(PROBE) && !data.contains(USER) && !data.contains("op://"));
    }
}

fn desktop(reference: CredentialReference) -> StoredConnection {
    StoredConnection::new_remote_desktop(
        "Desk".into(),
        RemoteDesktopParams {
            network_route: Default::default(),
            protocol: RemoteDesktopProtocol::Rdp,
            host: "test.invalid".into(),
            port: 3389,
            username: Some("manual".into()),
            password: Some("fallback".into()),
            credential_reference: Some(reference),
            domain: None,
            read_only: false,
            audio_playback: false,
            proxy: None,
            backend_preference: Default::default(),
            rdp: None,
        },
        None,
    )
}

#[test]
fn malformed_linked_runtime_data_cannot_fall_back_to_plaintext() {
    let mut runtime = StoredConnection::new_ssh("SSH".into(), ssh_params(None), None);
    runtime.params = format!("truncated local-1password-example {PROBE}");
    assert!(!runtime.params_for_storage().contains(PROBE));
    assert!(!serde_json::to_string(&runtime).unwrap().contains(PROBE));
}

#[test]
fn no_silent_lookup_or_manual_fallback_in_background() {
    with_master_key(|| {
        let (_temp, _, repo) = test_repository();
        let reference = add(&repo, Mode::Login);
        let params = ssh_params(Some(reference.clone()));
        let error = repo.resolve_ssh(params).unwrap_err();
        assert!(error.to_string().contains("1Password"));
        assert!(repo.resolve_connection(&desktop(reference)).is_err());
    });
}

#[test]
fn ssh_login_can_open_without_including_fields_in_connection_storage_or_debug() {
    with_master_key(|| {
        let (_temp, _, repo) = test_repository();
        let reference = add(&repo, Mode::Login);
        let raw =
            StoredConnection::new_ssh("Shell".into(), ssh_params(Some(reference.clone())), None);
        let runtime = repo
            .resolve_onepassword(&raw, access(&repo, &reference))
            .unwrap();
        let ssh = runtime.to_ssh_params().unwrap();
        assert_eq!(ssh.username, USER);
        assert!(matches!(ssh.auth_method,SshAuthMethod::Password{password} if password==PROBE));
        assert!(ssh.credential_reference.is_some());
        assert!(!raw.params.contains(PROBE));
        assert_private(&runtime);
    });
}

#[test]
fn username_can_be_manual_for_key_or_password_only_links() {
    with_master_key(|| {
        let (_temp, _, repo) = test_repository();
        for mode in [Mode::SshKey, Mode::Password] {
            let reference = add(&repo, mode);
            let raw = StoredConnection::new_ssh(
                "Shell".into(),
                ssh_params(Some(reference.clone())),
                None,
            );
            let runtime = repo
                .resolve_onepassword(&raw, access(&repo, &reference))
                .unwrap();
            let ssh = runtime.to_ssh_params().unwrap();
            assert_eq!(ssh.username, "manual-user");
            assert!(ssh.agent_forward_key.is_none());
            if mode == Mode::SshKey {
                assert!(
                    matches!(ssh.auth_method,SshAuthMethod::PrivateKeyContent{private_key,..} if private_key==PROBE)
                );
            }
            assert_private(&runtime);
        }
    });
}

#[test]
fn desktops_keep_the_reference_but_discard_the_runtime_password_on_save() {
    with_master_key(|| {
        let (_temp, _, repo) = test_repository();
        for mode in [Mode::Login, Mode::Password] {
            let reference = add(&repo, mode);
            let raw = desktop(reference.clone());
            let runtime = repo
                .resolve_onepassword(&raw, access(&repo, &reference))
                .unwrap();
            let d = runtime.to_remote_desktop_params().unwrap();
            assert_eq!(d.password.as_deref(), Some(PROBE));
            assert_eq!(
                d.username.as_deref(),
                Some(if mode == Mode::Login { USER } else { "manual" })
            );
            assert_private(&runtime);
        }
    });
}

#[test]
fn different_link_missing_id_pause_relink_or_lock_revokes_approval() {
    with_master_key(|| {
        let (_temp, _, repo) = test_repository();
        let r = add(&repo, Mode::Login);
        let other = add(&repo, Mode::Login);
        let d = desktop(r.clone());
        let mut forged = r.clone();
        forged.credential_id = other.credential_id;
        assert!(repo.authorize_onepassword(&forged).is_err());
        assert!(repo.authorize_onepassword(&r).is_ok());
        assert!(repo.resolve_onepassword(&d, access(&repo, &other)).is_err());
        let pending = access(&repo, &r);
        repo.pause_onepassword(true).unwrap();
        assert!(repo.authorize_onepassword(&r).is_err());
        assert!(repo.resolve_onepassword(&d, pending).is_err());
        repo.pause_onepassword(false).unwrap();
        let previous = access(&repo, &r);
        let next = Link::new("", "op://Other/New/password", Mode::Login).unwrap();
        repo.save_onepassword(Some(r.credential_id), "Lab", &next)
            .unwrap();
        assert!(repo.resolve_onepassword(&d, previous).is_err());
        let current = access(&repo, &r);
        crate::crypto::clear_master_key();
        assert!(repo.resolve_onepassword(&d, current).is_err());
    })
}
