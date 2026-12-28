use crate::Error;
use serde::{Deserialize, Serialize};

const MAX_REFERENCE: usize = 1024;
const MAX_ACCOUNT: usize = 255;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Provider {
    #[default]
    #[serde(rename = "onepassword")]
    OnePassword,
    #[serde(rename = "lastpass")]
    LastPass,
}

impl Provider {
    pub fn name(self) -> &'static str {
        match self {
            Self::OnePassword => "1Password",
            Self::LastPass => "LastPass",
        }
    }

    pub fn waiting_message(self) -> &'static str {
        match self {
            Self::OnePassword => {
                "Waiting for 1Password. Check the desktop app for an approval request."
            }
            Self::LastPass => "Waiting for the LastPass CLI…",
        }
    }

    pub fn action(self) -> &'static str {
        match self {
            Self::OnePassword => "Use 1Password",
            Self::LastPass => "Use LastPass",
        }
    }

    fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn link(self, account: &str, reference: &str, mode: Mode) -> Result<Link, Error> {
        match self {
            Self::OnePassword => {
                check_account(account)?;
                if !valid_reference(reference) {
                    return Err(Error::Reference);
                }
            }
            Self::LastPass => {
                check_email(account)?;
                if !lastpass_id(reference) || mode == Mode::SshKey {
                    return Err(Error::LastPassId);
                }
            }
        }
        Ok(Link(Settings {
            provider: self,
            account: account.into(),
            reference: reference.into(),
            mode,
        }))
    }
}

pub(crate) fn lastpass_id(id: &str) -> bool {
    (1..=20).contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_digit())
        && id.bytes().any(|b| b != b'0')
}

pub(crate) fn check_email(account: &str) -> Result<(), Error> {
    let (user, domain) = account.split_once('@').ok_or(Error::LastPassAccount)?;
    if account.len() > MAX_ACCOUNT
        || user.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || !crate::valid_label(account)
        || account.chars().any(char::is_whitespace)
    {
        return Err(Error::LastPassAccount);
    }
    Ok(())
}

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
    // Preserve the original 1Password record format on disk.
    #[serde(default, skip_serializing_if = "Provider::is_default")]
    provider: Provider,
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
        Provider::OnePassword.link(account, reference, mode)
    }

    pub fn decode(encoded: &str) -> Result<Self, Error> {
        let Settings {
            provider,
            account,
            reference,
            mode,
        } = serde_json::from_str(encoded).map_err(|_| Error::Reference)?;
        provider.link(&account, &reference, mode)
    }

    pub fn encode_for_encryption(&self) -> Result<String, Error> {
        serde_json::to_string(&self.0).map_err(|_| Error::Reference)
    }

    pub fn provider(&self) -> Provider {
        self.0.provider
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
