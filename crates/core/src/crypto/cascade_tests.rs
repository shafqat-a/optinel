use super::*;

const PASSPHRASE: &str = "synthetic-test-passphrase";
const SECRET: &str = "synthetic secret";

fn isolated(test: impl FnOnce()) {
    let _lock = crypto_test_lock().lock().unwrap_or_else(|p| p.into_inner());
    key_storage::with_test_data_dir(|_| {
        clear_in_memory_master_key_for_tests();
        test();
        clear_in_memory_master_key_for_tests();
    });
}

#[test]
fn new_local_records_and_verifier_use_cascade() {
    isolated(|| {
        set_master_key_for_session(PASSPHRASE).unwrap();
        let verification = get_current_verification_data().unwrap();
        assert!(verification.starts_with("OPTINELKDF3:"));
        assert!(verify_master_key(PASSPHRASE, &verification));
        assert!(!verify_master_key("wrong", &verification));
        let first = encrypt_password(SECRET);
        assert!(first.starts_with("ENC:C1:"));
        assert_ne!(first, encrypt_password(SECRET));
        assert_eq!(decrypt_password(&first), SECRET);
        clear_in_memory_master_key_for_tests();
        assert!(decrypt_password(&first).is_empty());
        verify_and_set_master_key_for_session(PASSPHRASE).unwrap();
        assert_eq!(decrypt_password(&first), SECRET);
        assert_eq!(decrypt_with_key(&first, PASSPHRASE).unwrap(), SECRET);
        assert!(decrypt_with_key(&first, "wrong").is_err());
    });
}

#[test]
fn a_keychain_value_cannot_be_substituted_for_an_extension_secret() {
    isolated(|| {
        set_master_key_for_session(PASSPHRASE).unwrap();
        let key = cascade::encrypt_field(SECRET, cascade::Field::PrivateKey).unwrap();
        assert!(decrypt_password(&key).is_empty());
        assert!(try_encrypt_password(&key).is_err());
        assert!(cascade::decrypt_field(&key, cascade::Field::Password).is_err());
        assert_eq!(
            cascade::decrypt_field(&key, cascade::Field::PrivateKey).unwrap(),
            SECRET
        );
    });
}

#[test]
fn portable_export_has_its_own_authenticated_domain() {
    isolated(|| {
        let export = encrypt_with_passphrase(SECRET, PASSPHRASE).unwrap();
        assert!(export.starts_with("ENC:CX1:"));
        assert_eq!(
            decrypt_with_passphrase(&export, PASSPHRASE).unwrap(),
            SECRET
        );
        assert!(decrypt_with_passphrase(&export, "wrong").is_err());
        let relabeled = export.replacen("ENC:CX1:", "ENC:C1:", 1);
        assert!(decrypt_with_key(&relabeled, PASSPHRASE).is_err());
        assert!(decrypt_with_passphrase(&relabeled, PASSPHRASE).is_err());
        assert!(decrypt_with_key(&export, PASSPHRASE).is_err());
    });
}

#[test]
fn previous_aes_records_open_and_rotate_without_an_in_place_upgrade() {
    isolated(|| {
        let spec = default_kdf_spec();
        let old_verifier = generate_key_verification_with_spec(PASSPHRASE, &spec).unwrap();
        let old_record = encrypt_blob_with_spec(SECRET, PASSPHRASE, &spec).unwrap();
        assert!(save_verification(&old_verifier));
        verify_and_set_master_key_for_session(PASSPHRASE).unwrap();
        assert_eq!(get_current_verification_data().unwrap(), old_verifier);
        assert_eq!(decrypt_password(&old_record), SECRET);
        assert_eq!(
            decrypt_with_passphrase(&old_record, PASSPHRASE).unwrap(),
            SECRET
        );
        let converted = re_encrypt_data(&old_record, PASSPHRASE, "new passphrase").unwrap();
        assert!(converted.starts_with("ENC:C1:"));
        assert_eq!(
            decrypt_with_key(&converted, "new passphrase").unwrap(),
            SECRET
        );
        assert!(decrypt_with_key(&converted, PASSPHRASE).is_err());
        assert!(re_encrypt_data(&old_record, "wrong", "new passphrase").is_err());
    });
}
