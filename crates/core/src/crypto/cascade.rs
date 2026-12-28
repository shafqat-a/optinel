//! Local storage envelope around the unchanged binary cascade-v1 wire record.
//! Version 1 fixes the Argon2id profile. Only the random salt is serialized,
//! so untrusted records cannot request a more expensive or weaker profile.
use super::{
    BASE64, CryptoError, KDF_SALT_LENGTH, KdfParams, KdfSpec, RAW_MASTER_KEY, VERIFICATION_MAGIC,
    active_kdf_spec, derive_key_with_cache, derive_key_with_spec,
};
use base64::Engine as _;
use rand::{RngCore, rngs::OsRng};
use zeroize::Zeroizing;

pub const LOCAL: &str = "ENC:C1:";
pub(super) const EXPORT: &str = "ENC:CX1:";
pub(super) const VERIFY: &str = "OPTINELKDF3:";
const HEADER: usize = 1 + KDF_SALT_LENGTH;
const DOMAIN: &[u8] = b"optinel/cascade-v1/argon2id\0";

/// Stable field codes, never Rust enum ordinals. Only local roles may appear
/// behind the local prefix. A header is untrusted until its tag verifies.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Field {
    Local = 1,
    Password = 2,
    PrivateKey = 3,
    Passphrase = 4,
    Automation = 5,
    Manager = 6,
    TeamKey = 7,
    WebDav = 8,
    ProviderKey = 9,
    ProviderHeaders = 10,
    ProviderProxy = 11,
    GlobalProxy = 12,
    Router = 13,
    Export = 250,
    Verifier = 251,
}

impl Field {
    fn prefix(self) -> &'static str {
        match self {
            Self::Verifier => VERIFY,
            Self::Export => EXPORT,
            _ => LOCAL,
        }
    }

    fn from_byte(code: u8) -> Option<Self> {
        [
            Self::Local,
            Self::Password,
            Self::PrivateKey,
            Self::Passphrase,
            Self::Automation,
            Self::Manager,
            Self::TeamKey,
            Self::WebDav,
            Self::ProviderKey,
            Self::ProviderHeaders,
            Self::ProviderProxy,
            Self::GlobalProxy,
            Self::Router,
            Self::Export,
            Self::Verifier,
        ]
        .into_iter()
        .find(|field| *field as u8 == code)
    }
}

fn new_spec() -> Result<KdfSpec, CryptoError> {
    let mut salt = [0; KDF_SALT_LENGTH];
    OsRng
        .try_fill_bytes(&mut salt)
        .map_err(|_| CryptoError::EncryptionFailed)?;
    Ok(KdfSpec::Argon2id {
        params: KdfParams::default_for_build(),
        salt,
    })
}

// During a single conversion, reuse the destination Argon2id profile even
// when the source verifier used the old KDF. The message salts, nonces and
// subkeys are fresh for every record. Never publish a new profile on failure.
thread_local! {
    static TARGET: std::cell::Cell<Option<KdfSpec>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn with_target<T>(verifier: &str, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<KdfSpec>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TARGET.set(self.0);
        }
    }
    let _restore = Restore(TARGET.replace(verification_spec(verifier)));
    work()
}

fn write_spec() -> Result<KdfSpec, CryptoError> {
    match TARGET.get().or_else(active_kdf_spec) {
        Some(spec @ KdfSpec::Argon2id { params, .. })
            if params == KdfParams::default_for_build() =>
        {
            Ok(spec)
        }
        _ => new_spec(),
    }
}

fn key(master: &str, spec: &KdfSpec, field: Field) -> Result<Zeroizing<[u8; 32]>, CryptoError> {
    if master.is_empty() {
        return Err(CryptoError::NoPasswordSet);
    }
    // Never cache the key of an unrelated export passphrase or a failed unlock.
    let derived = match field {
        Field::Export | Field::Verifier => derive_key_with_spec(master, spec),
        _ => derive_key_with_cache(master, spec),
    };
    derived
        .map(Zeroizing::new)
        .ok_or(CryptoError::EncryptionFailed)
}

fn aad(field: Field, header: &[u8]) -> Vec<u8> {
    [DOMAIN, field.prefix().as_bytes(), header].concat()
}

fn seal(master: &str, plaintext: &str, target: (Field, KdfSpec)) -> Result<String, CryptoError> {
    let (field, spec) = target;
    let KdfSpec::Argon2id { salt, .. } = spec else {
        return Err(CryptoError::EncryptionFailed);
    };
    let mut payload = Vec::from([field as u8]);
    payload.extend_from_slice(&salt);
    let key = key(master, &spec, field)?;
    let wire = optinel_cascade::seal(&key, plaintext.as_bytes(), &aad(field, &payload))
        .map_err(|_| CryptoError::EncryptionFailed)?;
    payload.extend_from_slice(&wire);
    Ok(format!("{}{}", field.prefix(), BASE64.encode(payload)))
}

struct Record {
    field: Field,
    spec: KdfSpec,
    payload: Vec<u8>,
}

impl Record {
    fn parse(encoded: &str, prefix: &str) -> Result<Self, CryptoError> {
        let error = CryptoError::DecryptionFailed;
        let body = encoded.strip_prefix(prefix).ok_or_else(|| error.clone())?;
        let payload = BASE64.decode(body).map_err(|_| error.clone())?;
        if payload.len() < HEADER + optinel_cascade::OVERHEAD {
            return Err(error);
        }
        let field = Field::from_byte(payload[0])
            .filter(|f| f.prefix() == prefix)
            .ok_or_else(|| error.clone())?;
        let salt = payload[1..HEADER].try_into().map_err(|_| error.clone())?;
        let spec = KdfSpec::Argon2id {
            params: KdfParams::default_for_build(),
            salt,
        };
        Ok(Self {
            field,
            spec,
            payload,
        })
    }

    fn open(&self, master: &str) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
        let key = key(master, &self.spec, self.field).map_err(|_| CryptoError::DecryptionFailed)?;
        let (header, wire) = self.payload.split_at(HEADER);
        optinel_cascade::open(&key, wire, &aad(self.field, header))
            .map_err(|_| CryptoError::DecryptionFailed)
    }

    fn text(&self, master: &str) -> Result<String, CryptoError> {
        let mut plaintext = self.open(master)?;
        std::str::from_utf8(&plaintext).map_err(|_| CryptoError::EncodingFailed)?;
        String::from_utf8(std::mem::take(&mut *plaintext)).map_err(|_| CryptoError::EncodingFailed)
    }
}

pub(super) fn verifier(master: &str) -> Result<String, CryptoError> {
    let spec = new_spec()?;
    seal(master, VERIFICATION_MAGIC, (Field::Verifier, spec))
}

pub(super) fn verification_spec(record: &str) -> Option<KdfSpec> {
    Some(Record::parse(record, VERIFY).ok()?.spec)
}

pub(super) fn verify(master: &str, record: &str) -> bool {
    Record::parse(record, VERIFY)
        .and_then(|data| data.open(master))
        .is_ok_and(|value| value.as_slice() == VERIFICATION_MAGIC.as_bytes())
}

pub(super) fn export(master: &str, plaintext: &str) -> Result<String, CryptoError> {
    seal(master, plaintext, (Field::Export, new_spec()?))
}

pub(super) fn import(master: &str, record: &str) -> Result<String, CryptoError> {
    Record::parse(record, EXPORT)?.text(master)
}

fn unlocked<T>(action: impl FnOnce(&str) -> Result<T, CryptoError>) -> Result<T, CryptoError> {
    let guard = RAW_MASTER_KEY
        .read()
        .map_err(|_| CryptoError::NoPasswordSet)?;
    let master = guard.as_ref().ok_or(CryptoError::NoPasswordSet)?;
    action(master)
}

pub(crate) fn encrypt_field(plaintext: &str, field: Field) -> Result<String, CryptoError> {
    unlocked(|master| encrypt_local(master, plaintext, field))
}

pub(crate) fn encrypt_local(
    master: &str,
    plaintext: &str,
    field: Field,
) -> Result<String, CryptoError> {
    if field.prefix() != LOCAL {
        return Err(CryptoError::EncryptionFailed);
    }
    seal(master, plaintext, (field, write_spec()?))
}

pub(crate) fn decrypt_field(data: &str, field: Field) -> Result<String, CryptoError> {
    unlocked(|master| decrypt_as(master, data, field))
}

pub(crate) fn decrypt_as(master: &str, data: &str, field: Field) -> Result<String, CryptoError> {
    if !data.starts_with(LOCAL) {
        if !super::is_encrypted(data) {
            return Err(CryptoError::DecryptionFailed);
        }
        return super::decrypt_with_key(data, master);
    }
    let record = Record::parse(data, LOCAL)?;
    if record.field != field {
        return Err(CryptoError::DecryptionFailed);
    }
    record.text(master)
}

pub(super) fn decrypt_local(master: &str, data: &str) -> Result<String, CryptoError> {
    Record::parse(data, LOCAL)?.text(master)
}

/// Rotation is transactional. Check both the incoming tag and the outgoing
/// record before the caller commits. Treat decrypted "ENC:" text as data.
pub(crate) fn rotate(
    data: &str,
    keys: (&str, &str),
    expected: Option<Field>,
) -> Result<String, CryptoError> {
    let (old, new) = keys;
    let (field, plaintext) = if data.starts_with(LOCAL) {
        let entry = Record::parse(data, LOCAL)?;
        if expected.is_some_and(|field| entry.field != field) {
            return Err(CryptoError::DecryptionFailed);
        }
        let plaintext = Zeroizing::new(entry.text(old)?);
        if old == new {
            return Ok(data.to_owned());
        }
        (entry.field, plaintext)
    } else {
        if expected.is_some_and(|field| field != Field::Local) && !super::is_encrypted(data) {
            return Err(CryptoError::DecryptionFailed);
        }
        (
            expected.unwrap_or(Field::Local),
            Zeroizing::new(super::decrypt_with_key(data, old)?),
        )
    };
    let encrypted = encrypt_local(new, &plaintext, field)?;
    let test = Record::parse(&encrypted, LOCAL)?;
    if test.field != field || test.open(new)?.as_slice() != plaintext.as_bytes() {
        return Err(CryptoError::EncryptionFailed);
    }
    Ok(encrypted)
}

/// These columns and settings were plain text before Cascade. Their old format
/// has no AES marker. Only the dedicated local envelope is interpreted here.
pub(crate) fn read_setting(stored: &str, field: Field) -> Result<String, CryptoError> {
    if stored.starts_with(LOCAL) {
        decrypt_field(stored, field)
    } else {
        Ok(stored.to_owned())
    }
}

pub(crate) fn seal_setting(value: &str, field: Field) -> Result<String, CryptoError> {
    if value.is_empty() {
        return Ok(String::new());
    }
    encrypt_field(value, field)
}

pub(crate) fn rotate_setting(
    value: &str,
    keys: (&str, &str),
    field: Field,
) -> Result<String, CryptoError> {
    if value.is_empty() {
        return Ok(String::new());
    }
    if value.starts_with(LOCAL) {
        return rotate(value, keys, Some(field));
    }
    let encrypted = encrypt_local(keys.1, value, field)?;
    let check = Zeroizing::new(decrypt_as(keys.1, &encrypted, field)?);
    if check.as_bytes() != value.as_bytes() {
        return Err(CryptoError::EncryptionFailed);
    }
    Ok(encrypted)
}
