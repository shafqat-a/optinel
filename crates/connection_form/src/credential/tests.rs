use one_core::storage::{CredentialReference, CredentialSummary};

use super::{
    CredentialCapabilities, CredentialSelectValue, build_reference, credential_select_items,
    normalize_reference,
};

fn summary() -> CredentialSummary {
    CredentialSummary {
        id: 42,
        link_mode: None,
        name: "Production".to_string(),
        username: Some("root".to_string()),
        has_password: true,
        has_private_key_path: true,
        has_private_key_content: false,
        has_passphrase: true,
        has_ssh_expect: false,
        sync_enabled: false,
        forward_to_agent: false,
        cloud_id: None,
        last_synced_at: None,
        team_id: None,
        owner_id: None,
        created_at: None,
        updated_at: None,
    }
}

#[test]
fn linked_login_uses_vault_username_without_putting_it_in_the_picker() {
    let mut login = summary();
    login.username = None;
    login.link_mode = Some(optinel_passwords::Mode::Login);
    login.cloud_id = Some("local-lastpass-example".into());
    assert!(login.picker_label().ends_with(" · LastPass"));
    let link = build_reference(
        CredentialSelectValue::Credential(login.id),
        CredentialCapabilities::login(),
        &[login.clone()],
    )
    .unwrap();
    assert!(link.username && link.password && !link.private_key);
    assert_eq!(link.credential_cloud_id, login.cloud_id);
    assert_eq!(
        link.password_manager(),
        Some(optinel_passwords::Provider::LastPass)
    );
    login.link_mode = Some(optinel_passwords::Mode::Password);
    let manual = build_reference(
        CredentialSelectValue::Credential(login.id),
        CredentialCapabilities::login(),
        &[login],
    )
    .unwrap();
    assert!(!manual.username && manual.password);
}

#[test]
fn ssh_link_chooses_auth_independently_of_the_hidden_manual_fields() {
    use optinel_passwords::Mode;
    let mut key = summary();
    key.link_mode = Some(Mode::SshKey);
    key.username = None;
    key.has_password = false;
    key.has_passphrase = false;
    key.has_private_key_path = false;
    key.has_private_key_content = true;
    let options = [key];
    let ssh = CredentialCapabilities::ssh_password();
    assert_eq!(credential_select_items(&options, ssh, None).len(), 2);
    assert_eq!(
        credential_select_items(&options, CredentialCapabilities::login(), None).len(),
        1
    );
    let link = build_reference(CredentialSelectValue::Credential(42), ssh, &options).unwrap();
    assert!(link.private_key && !link.password && !link.username);
    let mut login = summary();
    login.username = None;
    login.has_private_key_path = false;
    login.has_passphrase = false;
    login.link_mode = Some(Mode::Login);
    let login = build_reference(
        CredentialSelectValue::Credential(42),
        CredentialCapabilities::ssh_private_key(),
        &[login],
    )
    .unwrap();
    assert!(login.username && login.password && !login.private_key);
}

#[test]
fn manual_mode_has_no_credential_reference() {
    assert_eq!(
        None,
        build_reference(
            CredentialSelectValue::Manual,
            CredentialCapabilities::login(),
            &[summary()],
        )
    );
}

#[test]
fn a_new_reference_only_selects_supported_available_fields() {
    assert_eq!(
        Some(CredentialReference {
            credential_id: 42,
            credential_cloud_id: None,
            username: true,
            password: true,
            private_key: false,
            passphrase: false,
        }),
        build_reference(
            CredentialSelectValue::Credential(42),
            CredentialCapabilities::login(),
            &[summary()],
        )
    );
}

#[test]
fn a_password_only_credential_only_references_the_password() {
    let mut password_only = summary();
    password_only.username = None;
    password_only.has_private_key_path = false;
    password_only.has_passphrase = false;

    assert_eq!(
        Some(CredentialReference {
            credential_id: 42,
            credential_cloud_id: None,
            username: false,
            password: true,
            private_key: false,
            passphrase: false,
        }),
        build_reference(
            CredentialSelectValue::Credential(42),
            CredentialCapabilities::login(),
            &[password_only],
        )
    );
}

#[test]
fn password_and_private_key_are_mutually_exclusive() {
    let reference = build_reference(
        CredentialSelectValue::Credential(42),
        CredentialCapabilities::all(),
        &[summary()],
    )
    .expect("credential should be selectable");

    assert!(reference.password);
    assert!(!reference.private_key);
    assert!(!reference.passphrase);
}

#[test]
fn combined_capability_references_password_and_private_key_together() {
    let reference = build_reference(
        CredentialSelectValue::Credential(42),
        CredentialCapabilities::ssh_password_and_private_key(),
        &[summary()],
    )
    .expect("credential should be selectable");

    assert!(reference.username);
    assert!(reference.password);
    assert!(reference.private_key);
    assert!(reference.passphrase);
}

#[test]
fn combined_capability_keeps_both_factors_when_normalizing() {
    let combined = CredentialReference {
        credential_id: 42,
        credential_cloud_id: None,
        username: true,
        password: true,
        private_key: true,
        passphrase: true,
    };

    assert_eq!(
        combined,
        normalize_reference(
            combined.clone(),
            CredentialCapabilities::ssh_password_and_private_key(),
            None,
        )
    );

    // 单一认证方式仍保持互斥：密码优先，私钥与口令被清空。
    assert_eq!(
        CredentialReference {
            credential_id: 42,
            credential_cloud_id: None,
            username: true,
            password: true,
            private_key: false,
            passphrase: false,
        },
        normalize_reference(combined, CredentialCapabilities::login(), None)
    );
}

#[test]
fn normalization_uses_all_current_applicable_fields() {
    let reference = CredentialReference {
        credential_id: 42,
        credential_cloud_id: None,
        username: false,
        password: true,
        private_key: false,
        passphrase: false,
    };
    let mut missing_password = summary();
    missing_password.has_password = false;

    assert_eq!(
        CredentialReference {
            credential_id: 42,
            credential_cloud_id: None,
            username: true,
            password: false,
            private_key: false,
            passphrase: false,
        },
        normalize_reference(
            reference,
            CredentialCapabilities::login(),
            Some(&missing_password),
        )
    );
}

#[test]
fn normalization_expands_a_legacy_partial_reference_to_the_whole_credential() {
    let reference = CredentialReference {
        credential_id: 42,
        credential_cloud_id: None,
        username: false,
        password: true,
        private_key: false,
        passphrase: false,
    };

    assert_eq!(
        CredentialReference {
            credential_id: 42,
            credential_cloud_id: None,
            username: true,
            password: true,
            private_key: false,
            passphrase: false,
        },
        normalize_reference(reference, CredentialCapabilities::login(), Some(&summary()),)
    );
}

#[test]
fn selector_filters_credentials_without_an_applicable_field() {
    let mut key_only = summary();
    key_only.id = 7;
    key_only.name = "Key only".to_string();
    key_only.username = None;
    key_only.has_password = false;
    let items = credential_select_items(
        &[key_only, summary()],
        CredentialCapabilities::password_only(),
        None,
    );

    assert_eq!(2, items.len());
    assert_eq!(CredentialSelectValue::Manual, *items[0].value());
    assert_eq!(CredentialSelectValue::Credential(42), *items[1].value());
}
