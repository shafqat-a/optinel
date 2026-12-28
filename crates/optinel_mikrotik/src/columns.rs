use crate::Section;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::Path,
};
use uuid::Uuid;

/// A local preference. Only allowlisted column identifiers are ever written.
#[derive(Default, Serialize, Deserialize)]
pub struct Columns(BTreeMap<String, Vec<String>>);

fn checked(section: Section, fields: &[&str]) -> Vec<&'static str> {
    let mut list = vec![];
    for field in fields {
        if let Some(key) = section.available().find(|s| s == field)
            && !list.contains(&key)
        {
            list.push(key);
        }
    }
    list
}

/// Use a fixed ordering across mixed types. Comparing two numbers numerically
/// and falling back to lexical order for mixed pairs would not be transitive.
pub fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering::{Greater, Less};
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(x), Ok(y)) => return x.cmp(&y).then(a.cmp(b)),
        (Ok(_), Err(_)) => return Less,
        (Err(_), Ok(_)) => return Greater,
        _ => {}
    }
    let ip = |s: &str| {
        s.split('/')
            .next()
            .and_then(|v| v.parse::<std::net::IpAddr>().ok())
    };
    match (ip(a), ip(b)) {
        (Some(x), Some(y)) => x.cmp(&y).then(a.cmp(b)),
        (Some(_), None) => Less,
        (None, Some(_)) => Greater,
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

impl Columns {
    pub fn get(&self, section: Section) -> Vec<&'static str> {
        if let Some(stored) = self.0.get(section.path()) {
            let names = stored.iter().map(String::as_str).collect::<Vec<_>>();
            let result = checked(section, &names);
            if !result.is_empty() {
                return result;
            }
        }
        match section {
            Section::Interfaces => vec!["name", "type", "running", "rx-byte", "tx-byte"],
            Section::Queues => vec!["name", "target", "max-limit", "disabled"],
            Section::Nat => vec!["chain", "action", "protocol", "dst-port", "to-addresses"],
            Section::Dns => vec!["name", "address", "type", "ttl"],
            _ => section.columns().take(5).collect(),
        }
    }

    pub fn set(&mut self, section: Section, fields: &[&str]) {
        let valid = checked(section, fields);
        if valid.is_empty() {
            return self.reset(section);
        }
        self.0.insert(
            section.path().to_string(),
            valid.into_iter().map(String::from).collect(),
        );
    }

    pub fn reset(&mut self, section: Section) {
        self.0.remove(section.path());
    }

    pub fn load(file: &Path) -> io::Result<Self> {
        if !file.try_exists()? {
            return Ok(Self::default());
        }
        if fs::metadata(file)?.len() > 65536 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let raw: Self = serde_json::from_slice(&fs::read(file)?)?;
        let mut result = Self::default();
        for &section in Section::ALL {
            if raw.0.contains_key(section.path()) {
                result.set(section, &raw.get(section));
            }
        }
        Ok(result)
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        let root = file.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(root)?;
        let temp = root.join(format!(".{}.tmp", Uuid::new_v4()));
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.write(true).create_new(true).open(&temp)?;
        let result = (|| {
            f.write_all(&serde_json::to_vec(self)?)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&temp, file)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result
    }
}
