use super::{
    CredentialReference, CredentialRepository,
    repository::{encrypt_secret, decrypt_secret},
};
use crate::storage::manager::now;
use anyhow::{Result, ensure};
use optinel_1password::{Link, Mode};
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;
use zeroize::Zeroizing;

pub(super) const LOCAL_PREFIX: &str = "local-1password-";

/// A local opaque identity travels in the existing credential reference. It
/// must never identify a credential by an integer ID on another computer.
impl CredentialReference {
    pub fn is_onepassword(&self) -> bool {
        self.credential_cloud_id
            .as_deref()
            .is_some_and(|id| id.starts_with(LOCAL_PREFIX))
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
pub struct OnePasswordLink {
    pub id: i64,
    pub name: String,
    pub link: Link,
    identity: String,
    version: String,
}

impl OnePasswordLink {
    pub fn matches(&self, reference: &CredentialReference) -> bool {
        reference.credential_id == self.id
            && reference.credential_cloud_id.as_ref() == Some(&self.identity)
    }
}

impl CredentialRepository {
    pub fn onepassword_paused(&self) -> Result<bool> {
        self.conn.with_connection(|db| {
            Ok(db.query_row(
                "SELECT paused FROM onepassword_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )?)
        })
    }

    pub fn pause_onepassword(&self, paused: bool) -> Result<()> {
        self.conn.with_connection(|db| {
            ensure!(
                db.execute(
                    "UPDATE onepassword_settings SET paused = ?1 WHERE id = 1",
                    [paused]
                )? == 1,
                "Could not change 1Password settings."
            );
            Ok(())
        })
    }

    pub fn save_onepassword(&self, id: Option<i64>, name: &str, link: &Link) -> Result<i64> {
        let name = name.trim();
        ensure!(
            name.len() <= 256 && optinel_1password::valid_label(name),
            "Enter a short name for this Keychain link."
        );
        let encoded = Zeroizing::new(link.encode_for_encryption()?);
        let encrypted = encrypt_secret(Some(&encoded))?;
        let mode = mode_id(link.mode());
        let time = now();
        self.conn.with_connection(|db| {
            if let Some(id) = id {
                let changed = db.execute(
                    "UPDATE credential_entries SET name=?1,onepassword=?2,updated_at=?3
                     WHERE id=?4 AND onepassword IS NOT NULL AND onepassword_mode=?5",
                    params![name, encrypted, time, id, mode],
                )?;
                ensure!(
                    changed == 1,
                    "Link changed or missing. Create a new link to change the sign-in type."
                );
                return Ok(id);
            }
            let identity = format!("{LOCAL_PREFIX}{}", Uuid::new_v4());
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
    pub fn onepassword_link(&self, id: i64) -> Result<Option<OnePasswordLink>> {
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
        let decoded = Zeroizing::new(decrypt_secret(Some(version.clone()))?.unwrap_or_default());
        let link = Link::decode(&decoded)?;
        ensure!(
            identity.starts_with(LOCAL_PREFIX)
                && Some(link.mode()) == mode
                && optinel_1password::valid_label(&name),
            "Invalid local 1Password link. Create a new one in Keychain."
        );
        Ok(Some(OnePasswordLink {
            id,
            name,
            link,
            identity,
            version,
        }))
    }
}
