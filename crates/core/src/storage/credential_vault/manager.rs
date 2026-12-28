use super::{
    CredentialReference, CredentialRepository,
    repository::{encrypt_secret, decrypt_secret},
};
use crate::storage::manager::now;
use crate::crypto::cascade::Field;
use anyhow::{Result, ensure};
use optinel_passwords::{Link, Mode, Provider};
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;
use zeroize::Zeroizing;

// Keep the legacy encrypted column names so old 1Password links, local-only
// constraints, rotation and the export filters continue to work unchanged.
const ONE_PASSWORD: &str = "local-1password-";
const LAST_PASS: &str = "local-lastpass-";

fn prefix(provider: Provider) -> &'static str {
    match provider {
        Provider::OnePassword => ONE_PASSWORD,
        Provider::LastPass => LAST_PASS,
    }
}

pub(super) fn has_manager_prefix(raw: &str) -> bool {
    raw.contains(ONE_PASSWORD) || raw.contains(LAST_PASS)
}

pub(super) fn provider_from_id(id: &str) -> Option<Provider> {
    [Provider::OnePassword, Provider::LastPass]
        .into_iter()
        .find(|p| id.starts_with(prefix(*p)))
}

/// A local opaque identity travels in the existing credential reference. It
/// must never identify a credential by an integer ID on another computer.
impl CredentialReference {
    pub fn is_manager_link(&self) -> bool {
        self.password_manager().is_some()
    }
    pub fn password_manager(&self) -> Option<Provider> {
        self.credential_cloud_id
            .as_deref()
            .and_then(provider_from_id)
    }
}

fn mode_id(mode: Mode) -> i64 {
    match mode {
        Mode::Login => 1,
        Mode::Password => 2,
        Mode::SshKey => 3,
    }
}

pub(super) fn read_mode(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<Mode>> {
    match row.get::<_, Option<i64>>("onepassword_mode")? {
        None => Ok(None),
        Some(1) => Ok(Some(Mode::Login)),
        Some(2) => Ok(Some(Mode::Password)),
        Some(3) => Ok(Some(Mode::SshKey)),
        Some(_) => Err(rusqlite::Error::InvalidQuery),
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ManagerLink {
    pub id: i64,
    pub name: String,
    pub link: Link,
    identity: String,
    version: String,
}

impl ManagerLink {
    pub fn matches(&self, reference: &CredentialReference) -> bool {
        reference.credential_id == self.id
            && reference.credential_cloud_id.as_ref() == Some(&self.identity)
    }
}

impl CredentialRepository {
    pub fn manager_paused(&self, provider: Provider) -> Result<bool> {
        self.conn.with_connection(|db| {
            Ok(db.query_row(
                match provider {
                    Provider::OnePassword => "SELECT paused FROM onepassword_settings WHERE id = 1",
                    Provider::LastPass => "SELECT paused FROM lastpass_settings WHERE id = 1",
                },
                [],
                |r| r.get(0),
            )?)
        })
    }

    pub fn pause_manager(&self, provider: Provider, paused: bool) -> Result<()> {
        self.conn.with_connection(|db| {
            ensure!(
                db.execute(
                    match provider {
                        Provider::OnePassword =>
                            "UPDATE onepassword_settings SET paused = ?1 WHERE id = 1",
                        Provider::LastPass =>
                            "UPDATE lastpass_settings SET paused = ?1 WHERE id = 1",
                    },
                    [paused]
                )? == 1,
                "Could not change {} settings.",
                provider.name()
            );
            Ok(())
        })
    }

    pub fn save_manager_link(&self, id: Option<i64>, name: &str, link: &Link) -> Result<i64> {
        let name = name.trim();
        ensure!(
            name.len() <= 256 && optinel_passwords::valid_label(name),
            "Enter a short name for this Keychain link."
        );
        let encoded = Zeroizing::new(link.encode_for_encryption()?);
        let encrypted = encrypt_secret(Some(&encoded), Field::Manager)?;
        let mode = mode_id(link.mode());
        let prefix = prefix(link.provider());
        let time = now();
        self.conn.with_connection(|db| {
            if let Some(id) = id {
                let changed = db.execute(
                    "UPDATE credential_entries SET name=?1,onepassword=?2,updated_at=?3
                     WHERE id=?4 AND onepassword IS NOT NULL AND onepassword_mode=?5
                     AND substr(cloud_id,1,length(?6))=?6",
                    params![name, encrypted, time, id, mode, prefix],
                )?;
                ensure!(
                    changed == 1,
                    "Link changed or missing. Create a new link to change the sign-in type."
                );
                return Ok(id);
            }
            let identity = format!("{prefix}{}", Uuid::new_v4());
            db.execute(
                "INSERT INTO credential_entries
              (name,onepassword,onepassword_mode,cloud_id,created_at,updated_at)
              VALUES (?1,?2,?3,?4,?5,?5)",
                params![name, encrypted, mode, identity, time],
            )?;
            Ok(db.last_insert_rowid())
        })
    }

    /// Only used when the user opens the link editor or initiates a connection.
    pub fn manager_link(&self, id: i64) -> Result<Option<ManagerLink>> {
        let row = self.conn.with_connection(|db| {
            Ok(db
                .query_row(
                    "SELECT name,cloud_id,onepassword,onepassword_mode FROM credential_entries
                 WHERE id=?1 AND onepassword IS NOT NULL",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            read_mode(row)?,
                        ))
                    },
                )
                .optional()?)
        })?;
        let Some((name, identity, version, mode)) = row else {
            return Ok(None);
        };
        let decoded = Zeroizing::new(
            decrypt_secret(Some(version.clone()), Field::Manager)?.unwrap_or_default(),
        );
        let link = Link::decode(&decoded)?;
        ensure!(
            provider_from_id(&identity) == Some(link.provider())
                && Some(link.mode()) == mode
                && optinel_passwords::valid_label(&name),
            "Invalid password manager link. Create a new one in Keychain."
        );
        Ok(Some(ManagerLink {
            id,
            name,
            link,
            identity,
            version,
        }))
    }
}
