use super::team_key_envelope::{
    MIN_NEW_TEAM_KEY_CHARS, TeamKeyEnvelopeError, TeamKeyKdfParams, create_team_key_envelope,
    unlock_team_key,
};
use crate::crypto;

const PASSPHRASE: &str = "correct horse battery staple";

#[test]
fn saved_v2_team_keys_survive_the_desktop_rename() {
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

    // Fixed synthetic fixtures for the original v2 writer and the first Optinel preview.
    for wrapped in [
        "TNRv/QPT4wsOIuGruHi1dzyKNBUI6jp+uj7RADTYUneO3bP8Sqo7DDshnxIsXJJxXvCzS0u4CVfoX7LKgnnFHNkj",
        "TcVt+x3J+xEbKv+tomqveFHcRlQK6Dx4uDzfDjbaVHGM363iSKg9CjkjkRwuXpR3XPKzpeKHqZPv9LEhQBPN35HNcSU=",
    ] {
        let json = serde_json::json!({
            "version": 2,
            "kdf": "argon2id",
            "memory_kib": 32,
            "iterations": 1,
            "parallelism": 1,
            "salt": "AAECAwQFBgcICQoLDA0ODw==",
            "nonce": "EBESExQVFhcYGRob",
            "wrapped_data_key": wrapped,
        });
        let verification = format!("TEAMKEY2:{}", BASE64.encode(json.to_string()));
        let unlocked = unlock_team_key(&verification, PASSPHRASE).expect("saved v2 key");
        assert_eq!(
            BASE64.decode(unlocked.data_key).unwrap(),
            (64_u8..96).collect::<Vec<_>>()
        );
        assert_eq!(
            unlock_team_key(&verification, "incorrect passphrase"),
            Err(TeamKeyEnvelopeError::InvalidKeyOrEnvelope),
        );
    }
}

#[test]
fn v2_envelopes_use_random_salt_and_data_keys() {
    let params = TeamKeyKdfParams::for_tests();

    let first = create_team_key_envelope(PASSPHRASE, params).expect("first envelope");
    let second = create_team_key_envelope(PASSPHRASE, params).expect("second envelope");

    assert_ne!(first.verification, second.verification);
    assert_ne!(first.data_key, second.data_key);
    assert!(first.verification.starts_with("TEAMKEY2:"));
}

#[test]
fn v2_envelope_unlocks_only_with_the_correct_passphrase() {
    let created = create_team_key_envelope(PASSPHRASE, TeamKeyKdfParams::for_tests())
        .expect("create envelope");

    let unlocked = unlock_team_key(&created.verification, PASSPHRASE).expect("unlock envelope");
    let wrong = unlock_team_key(&created.verification, "wrong team passphrase");

    assert_eq!(created.data_key, unlocked.data_key);
    assert_eq!(Err(TeamKeyEnvelopeError::InvalidKeyOrEnvelope), wrong);
}

#[test]
fn v2_envelope_rejects_tampering() {
    let created = create_team_key_envelope(PASSPHRASE, TeamKeyKdfParams::for_tests())
        .expect("create envelope");
    let mut tampered = created.verification;
    let replacement = if tampered.ends_with('A') { 'B' } else { 'A' };
    tampered.pop();
    tampered.push(replacement);

    assert_eq!(
        Err(TeamKeyEnvelopeError::InvalidKeyOrEnvelope),
        unlock_team_key(&tampered, PASSPHRASE)
    );
}

#[test]
fn non_v2_verification_is_rejected() {
    let verification = crypto::generate_key_verification("legacy-key");

    assert_eq!(
        Err(TeamKeyEnvelopeError::InvalidKeyOrEnvelope),
        unlock_team_key(&verification, "legacy-key")
    );
}

#[test]
fn new_team_passphrases_require_twelve_characters() {
    let error = create_team_key_envelope("short", TeamKeyKdfParams::for_tests())
        .expect_err("short passphrase must fail");

    assert_eq!(
        TeamKeyEnvelopeError::KeyTooShort {
            minimum: MIN_NEW_TEAM_KEY_CHARS,
        },
        error
    );
}
