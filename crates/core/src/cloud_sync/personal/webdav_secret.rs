//! WebDAV settings are a separate local Cascade v1 role. Accept the old
//! application key for reading historical AES records only.
use crate::crypto::{
    self, CryptoError,
    cascade::{self, Field},
};
use zeroize::Zeroizing;

const LOCAL_FALLBACK_KEY: &[u8; 32] = b"navop-webdav-local-fallback-key!";

/// The settings input is plain text, even for a password starting with "ENC:".
pub fn seal(password: &str) -> Result<String, CryptoError> {
    if password.is_empty() {
        return Ok(String::new());
    }
    cascade::encrypt_field(password, Field::WebDav)
}

fn legacy(stored: &str) -> Result<String, CryptoError> {
    if stored.starts_with(cascade::LOCAL) {
        return Err(CryptoError::DecryptionFailed);
    }
    crypto::decrypt_with_key(stored, local_fallback_key())
}

pub fn open(stored: &str) -> String {
    if !crypto::is_encrypted(stored) {
        return stored.to_owned();
    }
    cascade::decrypt_field(stored, Field::WebDav)
        .or_else(|_| legacy(stored))
        .unwrap_or_default()
}

/// Check the old record before changing any settings. An unavailable key or
/// corrupt record must not become an empty password on disk.
pub fn reseal_with_keys(stored: &str, old_key: &str, new_key: &str) -> Result<String, CryptoError> {
    if stored.is_empty() {
        return Ok(String::new());
    }
    let plain = Zeroizing::new(if crypto::is_encrypted(stored) {
        cascade::decrypt_as(old_key, stored, Field::WebDav).or_else(|_| legacy(stored))?
    } else {
        stored.to_owned()
    });
    if old_key == new_key && stored.starts_with(cascade::LOCAL) {
        return Ok(stored.to_owned());
    }
    let encoded = cascade::encrypt_local(new_key, &plain, Field::WebDav)?;
    let test = Zeroizing::new(cascade::decrypt_as(new_key, &encoded, Field::WebDav)?);
    if test.as_bytes() != plain.as_bytes() {
        return Err(CryptoError::EncryptionFailed);
    }
    Ok(encoded)
}

fn local_fallback_key() -> &'static str {
    std::str::from_utf8(LOCAL_FALLBACK_KEY).unwrap_or("navop-webdav-local-fallback")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_webdav_secret_stays_readable_but_locked_writes_fail() {
        let _lock = crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crypto::clear_in_memory_master_key_for_tests();
        let old = crypto::encrypt_with_key("legacy-demo", local_fallback_key());
        assert_eq!("legacy-demo", open(&old));
        assert_eq!("legacy-plain", open("legacy-plain"));
        assert_eq!("", open("ENC:not-valid-base64!!"));
        assert!(seal("new-demo").is_err());
        assert!(seal("").unwrap().is_empty());
        assert_eq!("", open(""));
        let new = reseal_with_keys(&old, "old-pass", "new-pass").unwrap();
        assert!(new.starts_with("ENC:C1:"));
        assert_eq!(
            "legacy-demo",
            crypto::decrypt_with_key(&new, "new-pass").unwrap()
        );
    }

    #[test]
    fn webdav_credentials_are_purpose_bound_and_rotate_safely() {
        let _lock = crypto::crypto_test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crypto::set_master_key_for_session("session-one").unwrap();
        for input in ["example-private", "ENC:literal-not-a-header"] {
            let encoded = seal(input).unwrap();
            assert!(encoded.starts_with("ENC:C1:"));
            assert!(!encoded.contains(input));
            assert_eq!(input, open(&encoded));
            assert!(reseal_with_keys(&encoded, "wrong", "two").is_err());
            assert_eq!(
                encoded,
                reseal_with_keys(&encoded, "session-one", "session-one").unwrap()
            );
            let changed = reseal_with_keys(&encoded, "session-one", "two").unwrap();
            assert_eq!(input, crypto::decrypt_with_key(&changed, "two").unwrap());
            assert_eq!("", open(&changed));
            assert_eq!(
                "",
                open(&crypto::encrypt_password(input.trim_start_matches("ENC:")))
            );
        }
        crypto::clear_in_memory_master_key_for_tests();
    }
}
