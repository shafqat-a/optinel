//! Local-only MikroTik profiles. Keep the service, route, CA selection, login
//! and optional password in the SAME authenticated record. A saved password
//! cannot follow an edit to a different endpoint or TLS trust policy.
use super::{begin_vault_maintenance, connection::SqliteConnection};
use crate::crypto::{
    self,
    cascade::{self, Field},
};
use anyhow::{Result, anyhow, bail, ensure};
use optinel_mikrotik::Profile;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone)]
pub struct RouterRepository(SqliteConnection);

#[derive(Clone)]
pub struct SavedRouter {
    pub profile: Profile,
    pub revision: Uuid,
    pub has_password: bool,
}

pub enum Password {
    Keep,
    Forget,
    Replace(Zeroizing<String>),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    profile: Profile,
    revision: Uuid,
    password: String,
}

impl Drop for Record {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

impl Record {
    fn summary(&self) -> SavedRouter {
        SavedRouter {
            profile: self.profile.clone(),
            revision: self.revision,
            has_password: !self.password.is_empty(),
        }
    }

    fn decode(id: &str, payload: &str) -> Result<Self> {
        ensure!(
            payload.starts_with(cascade::LOCAL),
            "Invalid router record."
        );
        let data = Zeroizing::new(cascade::decrypt_field(payload, Field::Router)?);
        let record: Self =
            serde_json::from_str(&data).map_err(|_| anyhow!("Invalid router profile."))?;
        ensure!(record.profile.id.to_string() == id, "Router ID mismatch.");
        record.profile.validate()?;
        Ok(record)
    }

    fn load(db: &Connection, id: Uuid) -> Result<Option<Self>> {
        let key = id.to_string();
        let payload: Option<String> = db
            .query_row(
                "SELECT payload FROM optinel_routers WHERE id=?1",
                [&key],
                |r| r.get(0),
            )
            .optional()?;
        payload.map(|s| Self::decode(&key, &s)).transpose()
    }

    fn checked(db: &Connection, saved: &SavedRouter) -> Result<Self> {
        let row =
            Self::load(db, saved.profile.id)?.ok_or_else(|| anyhow!("Router was removed."))?;
        ensure!(
            row.revision == saved.revision && row.profile == saved.profile,
            "Router has changed."
        );
        Ok(row)
    }
}

fn exists(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='optinel_routers')",
        [],
        |r| r.get(0),
    )?)
}

impl RouterRepository {
    pub fn new(connection: SqliteConnection) -> Self {
        Self(connection)
    }

    pub fn list(&self) -> Result<Vec<SavedRouter>> {
        self.0.with_connection(|db| {
            if !exists(db)? {
                return Ok(vec![]);
            }
            let mut statement = db.prepare("SELECT id,payload FROM optinel_routers")?;
            let mut rows = statement.query([])?;
            let mut profiles = Vec::new();
            while let Some(row) = rows.next()? {
                let record = Record::decode(&row.get::<_, String>(0)?, &row.get::<_, String>(1)?)?;
                profiles.push(record.summary());
            }
            profiles.sort_by_cached_key(|p| p.profile.name.to_lowercase());
            Ok(profiles)
        })
    }

    pub fn password(&self, saved: &SavedRouter) -> Result<Zeroizing<String>> {
        self.0.with_connection(|db| {
            let mut row = Record::checked(db, saved)?;
            ensure!(!row.password.is_empty(), "No saved password.");
            Ok(Zeroizing::new(std::mem::take(&mut row.password)))
        })
    }

    pub fn save(
        &self,
        p: &Profile,
        revision: Option<Uuid>,
        password: Password,
    ) -> Result<SavedRouter> {
        p.validate()?;
        let _guard = begin_vault_maintenance().map_err(anyhow::Error::msg)?;
        ensure!(crypto::has_master_key(), "Unlock the vault first.");
        self.0.with_connection_mut(|db|{
            let tx=db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute_batch("CREATE TABLE IF NOT EXISTS optinel_routers(id TEXT PRIMARY KEY NOT NULL, payload TEXT NOT NULL)")?;
            let mut existing=Record::load(&tx,p.id)?;
            ensure!(existing.as_ref().map(|r|r.revision)==revision,"Router has changed.");
            let password=match password{
                Password::Forget=>String::new(),
                Password::Replace(mut v)=>{
                    ensure!(!v.is_empty() && v.len()<=4096 && !v.contains(['\0','\n','\r']),"Check the password.");
                    std::mem::take(&mut *v)
                }
                Password::Keep=>{
                    let row=existing.as_mut().ok_or_else(||anyhow!("Router was removed."))?;
                    ensure!(row.profile.same_login_target(p),"Re-enter the password for a different destination.");
                    std::mem::take(&mut row.password)
                }
            };
            let record=Record{profile:p.clone(),revision:Uuid::new_v4(),password};
            let data=Zeroizing::new(serde_json::to_string(&record)?);
            let payload=cascade::encrypt_field(&data,Field::Router)?;
            tx.execute("INSERT INTO optinel_routers(id,payload) VALUES (?1,?2) ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",params![p.id.to_string(),payload])?;
            tx.commit()?;
            Ok(record.summary())
        })
    }

    pub fn remove(&self, saved: &SavedRouter) -> Result<()> {
        let _guard = begin_vault_maintenance().map_err(anyhow::Error::msg)?;
        self.0.with_connection_mut(|db| {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            Record::checked(&tx, saved)?;
            tx.execute(
                "DELETE FROM optinel_routers WHERE id=?1",
                [saved.profile.id.to_string()],
            )?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Called only by the confirmed vault reset, which owns the maintenance lock.
    pub fn clear_for_reset(&self) -> Result<()> {
        self.0.with_connection(|db| {
            if exists(db)? {
                db.execute("DELETE FROM optinel_routers", [])?;
            }
            Ok(())
        })
    }
}

pub(super) fn rotate(tx: &Transaction<'_>, keys: (&str, &str)) -> Result<(usize, usize)> {
    if !exists(tx)? {
        return Ok((0, 0));
    }
    let mut stmt = tx.prepare("SELECT id,payload FROM optinel_routers ORDER BY id")?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut updated = 0;
    for (id, data) in &rows {
        if !data.starts_with(cascade::LOCAL) {
            bail!("Unrecognized router profile.");
        }
        let changed = cascade::rotate(data, keys, Some(Field::Router))?;
        if &changed != data {
            updated += tx.execute(
                "UPDATE optinel_routers SET payload=?1 WHERE id=?2",
                params![changed, id],
            )?;
        }
    }
    Ok((rows.len(), updated))
}
