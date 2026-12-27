use std::path::Path;

use anyhow::{Context, Result, anyhow};
use db::ipc::{IpcDriverManifest, IpcDriverRegistry};

use crate::extension::{ExtensionKind, ExtensionProvider, ExtensionSummary};

pub struct DatabaseDriverExtensionProvider;

impl ExtensionProvider for DatabaseDriverExtensionProvider {
    fn kind(&self) -> ExtensionKind {
        ExtensionKind::DatabaseDriver
    }

    fn list_installed(&self, root: &Path) -> Result<Vec<ExtensionSummary>> {
        if !root.exists() {
            return Ok(Vec::new());
        }
        Ok(IpcDriverRegistry::load_from_dir(root)
            .map_err(|error| anyhow!("Failed to load database drivers: {error}"))?
            .drivers()
            .iter()
            .map(to_summary)
            .collect())
    }

    fn install_from_dir(&self, dir: &Path) -> Result<ExtensionSummary> {
        let manifest = IpcDriverRegistry::load_driver_from_dir(dir)
            .map_err(|error| anyhow!("Failed to parse the driver manifest: {error}"))?;
        let manifest = manifest
            .as_ref()
            .ok_or_else(|| anyhow!("No driver.json found in {}", dir.display()))?;
        validate_packaged_entry(&manifest.manifest_dir, &manifest.entry.command)?;
        Ok(to_summary(manifest))
    }

    fn uninstall(&self, dir: &Path) -> Result<String> {
        let name = dir
            .file_name()
            .and_then(|name| name.to_str())
            .map(String::from)
            .ok_or_else(|| anyhow!("Invalid driver directory name: {}", dir.display()))?;
        std::fs::remove_dir_all(dir).with_context(|| format!("Remove driver directory {}", dir.display()))?;
        Ok(name)
    }
}

fn validate_packaged_entry(dir: &Path, command: &str) -> Result<()> {
    let command_path = Path::new(command);
    // Bare commands are resolved through PATH. Relative commands (including
    // `./sidecar`) are package-local and must exist before installation.
    if command_path.is_absolute() || command_path.parent().is_none() {
        return Ok(());
    }

    let entry = dir.join(command_path);
    let metadata = entry
        .metadata()
        .with_context(|| format!("Driver entry point does not exist: {}", entry.display()))?;
    if !metadata.is_file() {
        return Err(anyhow!("Driver entry point is not a file: {}", entry.display()));
    }

    Ok(())
}

fn to_summary(manifest: &IpcDriverManifest) -> ExtensionSummary {
    let description = if manifest.description.trim().is_empty() {
        format!("{} database driver", manifest.name)
    } else {
        manifest.description.clone()
    };
    let version = if manifest.version.is_empty() {
        "0.0.0".to_string()
    } else {
        manifest.version.clone()
    };

    let mut summary = ExtensionSummary::new(
        ExtensionKind::DatabaseDriver,
        manifest.id.clone(),
        version,
        manifest.manifest_dir.clone(),
    )
    .with_description(description)
    .with_driver_id(manifest.id.clone())
    .with_driver_api(manifest.api.clone())
    .with_driver_compatibility(manifest.compatibility.clone());

    if !manifest.ui.icon.is_empty() {
        summary = summary.with_icon(manifest.ui.icon.clone());
    }
    if let Some(port) = manifest.ui.default_port {
        summary = summary.with_default_port(port);
    }
    summary
}
