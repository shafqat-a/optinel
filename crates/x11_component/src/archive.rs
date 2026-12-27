use std::io::{Cursor, Read as _};
use std::path::{Path, PathBuf};

use zip::ZipArchive;

use crate::X11ComponentError;
use crate::manifest::{Artifact, ArtifactFormat};

const MAX_ARCHIVE_ENTRIES: usize = 4096;
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;

pub fn unpack(
    payload: &[u8],
    artifact: &Artifact,
    staging: &Path,
) -> Result<PathBuf, X11ComponentError> {
    match artifact.format {
        ArtifactFormat::Binary => write_binary(payload, artifact, staging)?,
        ArtifactFormat::Zip => unpack_zip(payload, staging)?,
    }
    let executable = staging.join(artifact.executable_relative_path());
    if !executable.is_file() {
        return Err(install("The release is missing the file specified by executable_path"));
    }
    make_executable(&executable)?;
    Ok(executable)
}

fn write_binary(
    payload: &[u8],
    artifact: &Artifact,
    staging: &Path,
) -> Result<(), X11ComponentError> {
    let path = staging.join(artifact.executable_relative_path());
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io_error)?;
    }
    std::fs::write(path, payload).map_err(io_error)
}

fn unpack_zip(payload: &[u8], staging: &Path) -> Result<(), X11ComponentError> {
    let mut archive = ZipArchive::new(Cursor::new(payload)).map_err(zip_error)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(install("ZIP entry count exceeds the safety limit"));
    }
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(zip_error)?;
        total = total
            .checked_add(entry.size())
            .filter(|size| *size <= MAX_UNPACKED_BYTES)
            .ok_or_else(|| install("Uncompressed ZIP size exceeds the safety limit"))?;
        extract_entry(&mut entry, staging)?;
    }
    Ok(())
}

fn extract_entry(
    entry: &mut zip::read::ZipFile<'_>,
    staging: &Path,
) -> Result<(), X11ComponentError> {
    if entry.name().contains('\\') || is_symlink(entry.unix_mode()) {
        return Err(install("The ZIP archive contains an unsupported path or symbolic link"));
    }
    let relative = entry
        .enclosed_name()
        .ok_or_else(|| install("The ZIP archive contains a path traversal"))?;
    let destination = staging.join(relative);
    if entry.is_dir() {
        return std::fs::create_dir_all(destination).map_err(io_error);
    }
    if !entry.is_file() {
        return Err(install("The ZIP archive contains a special file"));
    }
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(io_error)?;
    }
    let mut output = std::fs::File::create(destination).map_err(io_error)?;
    let expected = entry.size();
    let copied = std::io::copy(&mut entry.take(expected + 1), &mut output).map_err(io_error)?;
    if copied != expected {
        return Err(install("Unexpected uncompressed size for a ZIP entry"));
    }
    Ok(())
}

fn is_symlink(mode: Option<u32>) -> bool {
    mode.is_some_and(|mode| mode & 0o170000 == 0o120000)
}

/// 必须对原子提交后的最终路径执行，不能把 staging 绝对路径写进已安装 ICD。
#[cfg(target_os = "macos")]
pub(crate) fn rewrite_macos_icd(executable: &Path) -> Result<(), X11ComponentError> {
    let executable_dir = executable
        .parent()
        .ok_or_else(|| install("Missing macOS yserver runtime directory"))?;
    let loader = executable_dir.join("lib/libvulkan_kosmickrisp.dylib");
    let path = executable_dir.join("icd.d/kosmickrisp_mesa_icd.aarch64.json");
    if !path.is_file() {
        return Err(install("The macOS release is missing the KosmicKrisp ICD"));
    }
    if !loader.is_file() {
        return Err(install("The macOS release is missing the KosmicKrisp Vulkan driver"));
    }
    let mut document: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).map_err(io_error)?)
            .map_err(|_| install("The macOS ICD contains invalid JSON"))?;
    let library_path = document
        .get_mut("ICD")
        .and_then(|icd| icd.get_mut("library_path"))
        .ok_or_else(|| install("Missing library_path in the macOS ICD"))?;
    let current = library_path
        .as_str()
        .ok_or_else(|| install("The macOS ICD library_path must be a string"))?;
    if current != "@@YSERVER_ROOT@@/lib/libvulkan_kosmickrisp.dylib"
        && !current.ends_with("/lib/libvulkan_kosmickrisp.dylib")
    {
        return Err(install("The macOS ICD contains an unexpected Vulkan driver path"));
    }
    let expected = loader.display().to_string();
    if current == expected {
        return Ok(());
    }
    *library_path = serde_json::Value::String(expected);
    let rewritten = serde_json::to_vec_pretty(&document)
        .map_err(|error| install(format!("Could not serialize the macOS ICD: {error}")))?;
    let temporary = path.with_file_name(format!(
        ".kosmickrisp-{}-{:016x}.tmp",
        std::process::id(),
        rand::random::<u64>()
    ));
    atomic_replace(&path, &rewritten, &temporary)
}

#[cfg(target_os = "macos")]
fn atomic_replace(path: &Path, contents: &[u8], temporary: &Path) -> Result<(), X11ComponentError> {
    use std::io::Write as _;

    let result = (|| {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(temporary)
            .map_err(io_error)?;
        file.write_all(contents).map_err(io_error)?;
        file.sync_all().map_err(io_error)?;
        std::fs::rename(temporary, path).map_err(io_error)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

#[cfg(all(test, target_os = "macos"))]
mod tests;

fn make_executable(_path: &Path) -> Result<(), X11ComponentError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mut permissions = std::fs::metadata(_path).map_err(io_error)?.permissions();
        permissions.set_mode(0o700);
        std::fs::set_permissions(_path, permissions).map_err(io_error)?;
    }
    Ok(())
}

fn zip_error(error: zip::result::ZipError) -> X11ComponentError {
    install(error.to_string())
}

fn io_error(error: std::io::Error) -> X11ComponentError {
    install(error.to_string())
}

fn install(reason: impl Into<String>) -> X11ComponentError {
    X11ComponentError::Install(reason.into())
}
