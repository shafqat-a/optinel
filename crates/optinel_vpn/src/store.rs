use crate::Profile;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Clone)]
pub struct Store(PathBuf);

#[derive(Deserialize, Serialize)]
struct Catalog {
    version: u32,
    profiles: Vec<Profile>,
}

impl Store {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self(root.as_ref().join("vpn"))
    }

    pub fn list(&self) -> Result<Vec<Profile>> {
        let bytes = match fs::read(self.0.join("profiles.json")) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err.into()),
        };
        let catalog: Catalog = serde_json::from_slice(&bytes)
            .context("VPN profile file could not be read. The original file has been kept.")?;
        ensure!(
            catalog.version == 1,
            "This VPN profile file was written by a newer version of Optinel."
        );
        Ok(catalog.profiles)
    }

    fn lock(&self) -> Result<File> {
        let mut dir = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.recursive(true).create(&self.0)?;
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.0.join("profiles.lock"))?;
        lock.try_lock()
            .context("Another window is updating VPN profiles. Try again.")?;
        Ok(lock)
    }

    fn write(&self, mut profiles: Vec<Profile>) -> Result<()> {
        profiles.sort_by_cached_key(|p| p.name.to_lowercase());
        let bytes = serde_json::to_vec_pretty(&Catalog {
            version: 1,
            profiles,
        })?;
        let tmp = self.0.join(format!(".{}.tmp", Uuid::new_v4()));
        let mut opts = OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.write(true).create_new(true).open(&tmp)?;
        let result = (|| -> Result<()> {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp, self.0.join("profiles.json"))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }

    pub fn save(&self, mut profile: Profile, online: bool) -> Result<Profile> {
        profile.name = profile.name.trim().to_string();
        profile.validate()?;
        let _lock = self.lock()?;
        let mut rows = self.list()?;
        for row in rows.iter().filter(|p| p.id != profile.id) {
            ensure!(
                row.name.to_lowercase() != profile.name.to_lowercase(),
                "A VPN already has this name."
            );
            ensure!(
                profile.external.is_none() || row.external != profile.external,
                "This system VPN is already linked."
            );
        }
        if let Some(row) = rows.iter_mut().find(|p| p.id == profile.id) {
            ensure!(
                row.revision == profile.revision,
                "This profile has changed. Reopen it before editing."
            );
            row.name.clone_from(&profile.name);
            if row != &profile {
                ensure!(
                    !online,
                    "Disconnect the VPN before changing network settings."
                );
                profile.revision += 1;
            }
            *row = profile.clone();
        } else {
            ensure!(profile.revision == 0, "This VPN profile has been removed.");
            profile.revision = 1;
            rows.push(profile.clone());
        }
        self.write(rows)?;
        Ok(profile)
    }

    pub fn remove(&self, id: Uuid, online: bool, dependencies: &[String]) -> Result<()> {
        ensure!(!online, "Disconnect this VPN before removing it.");
        ensure!(
            dependencies.is_empty(),
            "Reassign these connections first — {}",
            dependencies.join(", ")
        );
        let _lock = self.lock()?;
        let mut rows = self.list()?;
        rows.retain(|p| p.id != id);
        self.write(rows)
    }
}
