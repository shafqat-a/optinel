use super::{test_repository, with_master_key};
use crate::storage::{CredentialEntry, traits::Repository};
use optinel_passwords::{Link, Mode};

fn link(mode: Mode) -> Link {
    Link::new("team.example", "op://Lab/Example/login", mode).unwrap()
}

#[test]
fn link_is_encrypted_local_only_and_unavailable_to_generic_exports() {
    with_master_key(|| {
        let (_temp, db, repo) = test_repository();
        let id = repo
            .save_manager_link(None, "Work", &link(Mode::Login))
            .unwrap();
        let summary = repo.get_summary(id).unwrap().unwrap();
        assert!(summary.has_password && !summary.sync_enabled && !summary.forward_to_agent);
        assert!(summary.username.is_none());
        let debug = format!("{summary:?} {}", serde_json::to_string(&summary).unwrap());
        assert!(!debug.contains("team.example") && !debug.contains("op://"));
        assert!(repo.list().unwrap().is_empty());
        assert!(repo.get(id).unwrap().is_none());
        assert!(
            repo.get_by_cloud_id(summary.cloud_id.as_ref().unwrap())
                .unwrap()
                .is_none()
        );
        assert!(repo.login_candidates().unwrap().is_empty());
        db.with_connection(|conn| {
            let encrypted: String = conn.query_row(
                "SELECT onepassword FROM credential_entries WHERE id=?1 AND username IS NULL
                    AND password IS NULL AND private_key_content IS NULL AND passphrase IS NULL",
                [id],
                |row| row.get(0),
            )?;
            assert!(encrypted.starts_with("ENC:") && !encrypted.contains("op://"));
            Ok(())
        })
        .unwrap();
        let mut plain = CredentialEntry::new("Overwrite");
        plain.id = Some(id);
        assert!(repo.update(&plain).is_err());
        assert!(repo.update_sync_status(id, Some("remote"), None).is_err());
    });
}

#[test]
fn links_follow_key_rotation_and_are_not_resolved_during_listing() {
    with_master_key(|| {
        let (_temp, db, repo) = test_repository();
        let original = link(Mode::Login);
        let id = repo.save_manager_link(None, "Work", &original).unwrap();
        assert!(repo.manager_link(id).unwrap().unwrap().link == original);
        crate::storage::master_key_rotation::re_encrypt_secrets(
            &db,
            "credential-vault-test-key",
            "new-key-for-test",
        )
        .unwrap();
        crate::crypto::clear_master_key();
        assert!(repo.get_summary(id).unwrap().unwrap().has_username());
        assert!(repo.manager_link(id).is_err());
        crate::crypto::set_master_key_for_session("new-key-for-test").unwrap();
        assert!(repo.manager_link(id).unwrap().unwrap().link == original);
        repo.pause_manager(optinel_passwords::Provider::OnePassword, true)
            .unwrap();
        assert!(
            repo.manager_paused(optinel_passwords::Provider::OnePassword)
                .unwrap()
        );
        repo.pause_manager(optinel_passwords::Provider::OnePassword, false)
            .unwrap();
        assert!(
            !repo
                .manager_paused(optinel_passwords::Provider::OnePassword)
                .unwrap()
        );
    });
}

#[test]
fn linking_requires_optinel_unlock_and_valid_local_name() {
    let _guard = super::crypto_guard();
    crate::crypto::clear_master_key();
    let (_temp, _, repo) = test_repository();
    assert!(
        repo.save_manager_link(None, "Work", &link(Mode::Password))
            .is_err()
    );
}

#[test]
fn local_link_labels_cannot_reorder_the_destination() {
    with_master_key(|| {
        let (_temp, _, repo) = test_repository();
        for name in ["", "first\nsecond", "foo\u{202e}example", "foo\u{2028}site"] {
            assert!(
                repo.save_manager_link(None, name, &link(Mode::Password))
                    .is_err()
            );
        }
    });
}

#[test]
fn editing_a_link_preserves_identity_and_never_replaces_an_ordinary_entry() {
    with_master_key(|| {
        let (_temp, _db, repo) = test_repository();
        let mut ordinary = CredentialEntry::new("Local");
        let local = repo.insert(&mut ordinary).unwrap();
        assert!(
            repo.save_manager_link(Some(local), "Work", &link(Mode::Login))
                .is_err()
        );
        assert!(
            repo.save_manager_link(None, "  ", &link(Mode::Login))
                .is_err()
        );
        let id = repo
            .save_manager_link(None, "Work", &link(Mode::SshKey))
            .unwrap();
        let before = repo.get_summary(id).unwrap().unwrap();
        assert!(before.has_private_key_content && !before.has_password);
        assert_eq!(
            repo.save_manager_link(Some(id), "Rename", &link(Mode::SshKey))
                .unwrap(),
            id
        );
        let after = repo.get_summary(id).unwrap().unwrap();
        assert_eq!(after.name, "Rename");
        assert_eq!(before.cloud_id, after.cloud_id);
        assert!(repo.get(local).unwrap().is_some());
    });
}
