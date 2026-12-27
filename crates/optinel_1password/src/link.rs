use crate::Error;
use serde::{Deserialize, Serialize};

const MAX_REFERENCE: usize = 1024;
const MAX_ACCOUNT: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Login,
    Password,
    SshKey,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    account: String,
    reference: String,
    mode: Mode,
}

/// Constructed from a local Keychain edit or a decrypted link. Deliberately
/// excludes Debug and general serialization (including sync and export).
#[derive(Clone, PartialEq, Eq)]
pub struct Link(Settings);

pub fn valid_reference(value: &str) -> bool {
    let Some(path) = value.strip_prefix("op://") else {
        return false;
    };
    value.len() <= MAX_REFERENCE
        && (3..=4).contains(&path.split('/').count())
        && path.split('/').all(valid_component)
}

fn valid_component(part: &str) -> bool {
    !matches!(part, "" | "." | "..")
        && part.trim() == part
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_. ".contains(&b))
}

pub(crate) fn valid_id(value: &str) -> bool {
    (1..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_alphanumeric())
}

pub(crate) fn check_account(value: &str) -> Result<(), Error> {
    if value.is_empty() {
        return Ok(());
    }
    if value.len() > MAX_ACCOUNT
        || !value.as_bytes()[0].is_ascii_alphanumeric()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err(Error::Account);
    }
    Ok(())
}

impl Link {
    pub fn new(account: &str, reference: &str, mode: Mode) -> Result<Self, Error> {
        check_account(account)?;
        if !valid_reference(reference) {
            return Err(Error::Reference);
        }
        Ok(Self(Settings {
            account: account.into(),
            reference: reference.into(),
            mode,
        }))
    }

    pub fn decode(encoded: &str) -> Result<Self, Error> {
        let Settings {
            account,
            reference,
            mode,
        } = serde_json::from_str(encoded).map_err(|_| Error::Reference)?;
        Self::new(&account, &reference, mode)
    }

    pub fn encode_for_encryption(&self) -> Result<String, Error> {
        serde_json::to_string(&self.0).map_err(|_| Error::Reference)
    }

    pub fn account(&self) -> &str {
        &self.0.account
    }
    pub fn reference(&self) -> &str {
        &self.0.reference
    }
    pub fn mode(&self) -> Mode {
        self.0.mode
    }

    pub(crate) fn username(&self) -> String {
        // The reference was validated as a field of this item. Even if the
        // password is in a custom section, use the built-in username field.
        let mut parts = self.reference().trim_start_matches("op://").split('/');
        format!(
            "op://{}/{}/username",
            parts.next().unwrap(),
            parts.next().unwrap()
        )
    }
}
