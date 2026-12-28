//! LastPass uses the current agent session. Only list names and IDs on Browse.
//! Each approved request rechecks the account, then verifies the returned ID
//! because the CLI can also match a numeric name if the item was deleted.
use crate::{
    Cancel, Error, Item, Link, Mode, Resolved, valid_label,
    link::{check_email, lastpass_id},
    process::{lastpass_executable, lastpass_request},
    provider::{Run, FIELD_LIMIT, METADATA_LIMIT},
};
use std::collections::HashSet;
use zeroize::Zeroizing;

const STATUS_LIMIT: usize = 1024;
const LIST_FORMAT: &str = "--format=%ai\t%an\x1e";
const LOGIN_FORMAT: &str = "--format=\x1e%au\x1f%ap\x1e";
const PASSWORD_FORMAT: &str = "--format=\x1e%ap\x1e";

pub fn lastpass_items(account: &str, cancel: &Cancel) -> Result<(String, Vec<Item>), Error> {
    let path = lastpass_executable()?;
    browse_with(account, cancel, &mut lastpass_request(&path))
}

pub(crate) fn read(link: &Link, full: bool, cancel: &Cancel) -> Result<Resolved, Error> {
    let path = lastpass_executable()?;
    read_with((link, full), cancel, &mut lastpass_request(&path))
}

fn active(cancel: &Cancel) -> Result<(), Error> {
    if cancel.cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(())
}

fn check_version(cancel: &Cancel, run: Run) -> Result<(), Error> {
    active(cancel)?;
    let bytes = run(&["--version"], STATUS_LIMIT, cancel)?;
    let version = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|s| s.trim().strip_prefix("LastPass CLI v"))
        .and_then(|s| {
            s.split('.')
                .map(|n| n.parse::<u32>().ok())
                .collect::<Option<Vec<_>>>()
        });
    match version.as_deref() {
        Some([a, b, c]) if (*a, *b, *c) >= (1, 6, 2) => Ok(()),
        _ => Err(Error::LastPassMissing),
    }
}

fn check_account(expected: &str, cancel: &Cancel, run: Run) -> Result<String, Error> {
    active(cancel)?;
    let bytes = run(&["status", "--color=never"], STATUS_LIMIT, cancel)?;
    let email = std::str::from_utf8(&bytes)
        .ok()
        .and_then(|s| s.strip_prefix("Logged in as "))
        .and_then(|s| s.strip_suffix(".\n"))
        .ok_or(Error::LastPassLocked)?;
    check_email(email).map_err(|_| Error::LastPassLocked)?;
    if !expected.is_empty() && !expected.eq_ignore_ascii_case(email) {
        return Err(Error::LastPassMismatch);
    }
    active(cancel)?;
    Ok(email.to_owned())
}

fn browse_with(account: &str, cancel: &Cancel, run: Run) -> Result<(String, Vec<Item>), Error> {
    if !account.is_empty() {
        check_email(account)?;
    }
    check_version(cancel, run)?;
    let email = check_account(account, cancel, run)?;
    let bytes = run(
        &["ls", "--sync=now", "--color=never", LIST_FORMAT],
        METADATA_LIMIT,
        cancel,
    )?;
    check_account(&email, cancel, run)?;
    Ok((email, parse_list(&bytes)?))
}

fn parse_list(bytes: &[u8]) -> Result<Vec<Item>, Error> {
    let input = std::str::from_utf8(bytes).map_err(|_| Error::Invalid)?;
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for record in input.split_terminator('\n') {
        let (id, title) = record
            .strip_suffix('\x1e')
            .and_then(|r| r.split_once('\t'))
            .ok_or(Error::Invalid)?;
        // Share headers and unsynced items are not linkable.
        if title.trim().is_empty() || id == "0" {
            continue;
        }
        if !lastpass_id(id) || !valid_label(title) || !seen.insert(id) {
            return Err(Error::Invalid);
        }
        items.push(Item {
            id: id.into(),
            title: title.into(),
            category: "LASTPASS".into(),
        });
    }
    items.sort_by_cached_key(|v| v.title.to_lowercase());
    Ok(items)
}

fn read_with((link, full): (&Link, bool), cancel: &Cancel, run: Run) -> Result<Resolved, Error> {
    check_version(cancel, run)?;
    check_account(link.account(), cancel, run)?;
    let login = full && link.mode() == Mode::Login;
    // Only the header contains the ID. Field formatting runs after lpass
    // enforces any per-item reprompt. No notes, URLs or custom fields are
    // printed, and no account name or field value occurs in argv.
    let format = if login { LOGIN_FORMAT } else { PASSWORD_FORMAT };
    let args = [
        "show",
        "--sync=now",
        "--color=always",
        "--title-format=%ai",
        format,
        link.reference(),
    ];
    let data = run(&args, FIELD_LIMIT, cancel)?;
    check_account(link.account(), cancel, run)?;
    let value = decode_read(&data, link.reference(), login)?;
    active(cancel)?;
    Ok(value)
}

fn decode_read(bytes: &[u8], id: &str, login: bool) -> Result<Resolved, Error> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Invalid)?;
    let (actual, body) = text.split_once('\n').ok_or(Error::LastPassUnavailable)?;
    if actual != id {
        return Err(Error::LastPassId);
    }
    // lpass applies the selected format once per field. Every framed line
    // must agree. Preserve the actual password including surrounding spaces.
    let mut rows = body.strip_suffix('\n').ok_or(Error::Invalid)?.split('\n');
    let first = rows.next().ok_or(Error::Password)?;
    if !rows.all(|line| line == first) {
        return Err(Error::Invalid);
    }
    let fields = first
        .strip_prefix('\x1e')
        .and_then(|s| s.strip_suffix('\x1e'))
        .ok_or(Error::Password)?;
    let (username, password) = if login {
        let (user, secret) = fields.split_once('\x1f').ok_or(Error::Username)?;
        if !valid_label(user) {
            return Err(Error::Username);
        }
        (Some(Zeroizing::new(user.to_owned())), secret)
    } else {
        (None, fields)
    };
    if password.is_empty() || password.contains(['\x1e', '\x1f', '\r', '\0']) {
        return Err(Error::Password);
    }
    Ok(Resolved {
        username,
        secret: Zeroizing::new(password.to_owned()),
        mode: if login { Mode::Login } else { Mode::Password },
    })
}

#[cfg(test)]
mod tests;
