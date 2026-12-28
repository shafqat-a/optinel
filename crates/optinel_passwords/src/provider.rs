use crate::{
    Cancel, Error, Link, Mode,
    link::{check_account, valid_id},
    process::request,
};
use serde::Deserialize;
use zeroize::Zeroizing;

pub(crate) const METADATA_LIMIT: usize = 16 * 1024 * 1024;
pub(crate) const FIELD_LIMIT: usize = 64 * 1024;
const CATEGORIES: &str = "Login,Password,Server,Database,SSH Key";

#[derive(Clone, Deserialize)]
pub struct Vault {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Deserialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub category: String,
}

impl Item {
    pub fn link(&self, account: &str, vault: &Vault) -> Result<Link, Error> {
        if !valid_id(&self.id) || !valid_id(&vault.id) {
            return Err(Error::Invalid);
        }
        let (mode, field) = match self.category.as_str() {
            "PASSWORD" => (Mode::Password, "password"),
            "SSH_KEY" => (Mode::SshKey, "private key"),
            "SERVER" | "DATABASE" | "LOGIN" => (Mode::Login, "password"),
            _ => return Err(Error::Invalid),
        };
        Link::new(
            account,
            &format!("op://{}/{}/{field}", vault.id, self.id),
            mode,
        )
    }
}

/// These buffers belong to a single user-initiated action. They are never
/// cached or serialized and are wiped when the caller consumes or drops them.
pub struct Resolved {
    pub username: Option<Zeroizing<String>>,
    pub secret: Zeroizing<String>,
    pub mode: Mode,
}

pub(crate) type Run<'a> =
    &'a mut dyn FnMut(&[&str], usize, &Cancel) -> Result<Zeroizing<Vec<u8>>, Error>;

fn account_args<'a>(args: &mut Vec<&'a str>, account: &'a str) -> Result<(), Error> {
    check_account(account)?;
    if !account.is_empty() {
        args.extend(["--account", account]);
    }
    Ok(())
}

pub fn vaults(account: &str, cancel: &Cancel) -> Result<Vec<Vault>, Error> {
    let mut args = vec!["vault", "list", "--format=json"];
    account_args(&mut args, account)?;
    parse_vaults(&request(&args, METADATA_LIMIT, cancel)?)
}

/// Only fetch item summaries after the user chooses a vault.
pub fn items(account: &str, vault: &str, cancel: &Cancel) -> Result<Vec<Item>, Error> {
    if !valid_id(vault) {
        return Err(Error::Invalid);
    }
    let mut args = vec![
        "item",
        "list",
        "--format=json",
        "--vault",
        vault,
        "--categories",
        CATEGORIES,
    ];
    account_args(&mut args, account)?;
    parse_items(&request(&args, METADATA_LIMIT, cancel)?)
}

/// Keep approval labels on one line and prevent one label from reordering
/// adjacent addresses. Ordinary right-to-left text needs no override.
pub fn valid_label(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= 2048 && !name.chars().any(|c| {
        c.is_control() || matches!(
            c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
    })
}

fn parse_items(bytes: &[u8]) -> Result<Vec<Item>, Error> {
    let mut list: Vec<Item> = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
    if !list
        .iter()
        .all(|v| valid_id(&v.id) && valid_label(&v.title) && valid_label(&v.category))
    {
        return Err(Error::Invalid);
    }
    list.sort_by_cached_key(|v| v.title.to_lowercase());
    Ok(list)
}

fn parse_vaults(bytes: &[u8]) -> Result<Vec<Vault>, Error> {
    let mut list: Vec<Vault> = serde_json::from_slice(bytes).map_err(|_| Error::Invalid)?;
    if !list.iter().all(|v| valid_id(&v.id) && valid_label(&v.name)) {
        return Err(Error::Invalid);
    }
    list.sort_by_cached_key(|v| v.name.to_lowercase());
    Ok(list)
}

pub fn resolve(link: &Link, cancel: &Cancel) -> Result<Resolved, Error> {
    resolve_fields(link, true, cancel)
}

pub fn password(link: &Link, cancel: &Cancel) -> Result<Resolved, Error> {
    resolve_fields(link, false, cancel)
}

fn resolve_fields(link: &Link, full: bool, cancel: &Cancel) -> Result<Resolved, Error> {
    match link.provider() {
        crate::Provider::OnePassword => read_with((link, full), cancel, &mut request),
        crate::Provider::LastPass => crate::lastpass::read(link, full, cancel),
    }
}

fn read_with((link, full): (&Link, bool), cancel: &Cancel, run: Run) -> Result<Resolved, Error> {
    if !full && link.mode() == Mode::SshKey {
        return Err(Error::Password);
    }
    let mut read = |path: &str| -> Result<Zeroizing<String>, Error> {
        if cancel.cancelled() {
            return Err(Error::Cancelled);
        }
        let mut args = vec!["read", "--no-newline", path];
        account_args(&mut args, link.account())?;
        let bytes = run(&args, FIELD_LIMIT, cancel)?;
        let value = std::str::from_utf8(&bytes).map_err(|_| Error::Invalid)?;
        Ok(Zeroizing::new(value.to_owned()))
    };
    let username = if full && link.mode() == Mode::Login {
        let user = read(&link.username())?;
        if !valid_label(&user) {
            return Err(Error::Username);
        }
        Some(user)
    } else {
        None
    };
    let secret = if link.mode() == Mode::SshKey {
        let key = read(&format!("{}?ssh-format=openssh", link.reference()))?;
        // Test link and sign-in share the same parser. This mode has no
        // passphrase prompt, so only an unlocked OpenSSH key can be used.
        let parsed =
            ssh_key::PrivateKey::from_openssh(key.as_bytes()).map_err(|_| Error::PrivateKey)?;
        if parsed.is_encrypted() {
            return Err(Error::PrivateKey);
        }
        key
    } else {
        let password = read(link.reference())?;
        if password.is_empty() || password.contains(['\0', '\n', '\r']) {
            return Err(Error::Password);
        }
        password
    };
    if cancel.cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(Resolved {
        username,
        secret,
        mode: link.mode(),
    })
}

#[cfg(test)]
mod tests;
