//! The same master password remains valid throughout this opt-in upgrade.
//! SQLite commits the complete set of local rows or rolls them all back.
//! Independent files are replaced atomically afterwards and may be retried.
use crate::{cloud_sync::personal::reseal_webdav_password_with_keys, crypto, key_storage};
use super::{MasterKeyRotationStats, connection::SqliteConnection, re_encrypt_secrets};

static MAINTENANCE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

/// Serialize conversions, password changes and vault resets across windows.
pub fn begin_vault_maintenance() -> Result<parking_lot::MutexGuard<'static, ()>, String> {
    MAINTENANCE.try_lock().ok_or_else(|| {
        "Another vault operation is in progress. Try again once it finishes.".to_owned()
    })
}

pub struct VaultUpgrade {
    pub stats: MasterKeyRotationStats,
    /// Encrypted settings value for the app to publish if it is still current.
    pub webdav: String,
    pub proxy: String,
    pub verifier_saved: bool,
    pub unlock_protected: bool,
    pub session_protected: bool,
}

/// No uploads, sync triggers, key-version changes or password-manager requests.
pub fn upgrade_local_vault(
    db: &SqliteConnection,
    master: &str,
    webdav: &str,
    proxy: &str,
) -> Result<VaultUpgrade, String> {
    let _operation = begin_vault_maintenance()?;
    if !crypto::has_master_key() {
        return Err("Unlock the vault before starting an upgrade.".into());
    }
    let previous = crypto::get_current_verification_data()
        .ok_or("Could not read the master key verification file.")?;
    let target = crypto::prepare_vault_upgrade(master, &previous).map_err(|err| match err {
        crypto::CryptoError::InvalidOldPassword => "Incorrect master key. No changes saved.",
        _ => "Could not verify this vault. No changes saved.",
    })?;
    let (webdav, proxy, stats) = crypto::cascade::with_target(&target, || -> Result<_, String> {
        let proxy = crypto::cascade::rotate_setting(
            proxy,
            (master, master),
            crypto::cascade::Field::GlobalProxy,
        )
        .map_err(|_| "The proxy password could not be verified. No changes saved.")?;
        let webdav = reseal_webdav_password_with_keys(webdav, master, master)
            .map_err(|_| "The WebDAV password could not be verified. No changes saved.")?;
        if !crypto::has_master_key()
            || crypto::get_current_verification_data().as_ref() != Some(&previous)
        {
            return Err("The vault changed. Unlock it again before upgrading.".into());
        }
        let stats = re_encrypt_secrets(db, master, master).map_err(|_| {
            "Could not verify or write all local records. The database upgrade was rolled back."
        })?;
        Ok((webdav, proxy, stats))
    })?;
    // The master password does not change. An interrupted file update leaves
    // a usable old verifier and a readable database, safe to upgrade again.
    let current = crypto::has_master_key()
        && crypto::get_current_verification_data().as_ref() == Some(&previous);
    let verifier_saved = current
        && (target == previous
            || (crypto::save_verification(&target)
                && crypto::activate_kdf_from_verification(&target)
                && crypto::republish_master_key()));
    let unlock_protected = current && key_storage::protect_legacy_unlock(master).is_ok();
    let session_protected = current && key_storage::protect_legacy_session().is_ok();
    Ok(VaultUpgrade {
        stats,
        webdav,
        proxy,
        verifier_saved,
        unlock_protected,
        session_protected,
    })
}
