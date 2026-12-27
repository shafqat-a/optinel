use anyhow::{Result, ensure};
use std::path::Path;

use super::{HelperProcessConfig, RemoteDesktopConnectionOptions};

pub(super) fn wrap(
    helper: &HelperProcessConfig,
    relay: &Path,
    port: u16,
    options: &RemoteDesktopConnectionOptions,
) -> Result<HelperProcessConfig> {
    ensure!(
        Path::new("/usr/bin/bwrap").is_file() && Path::new("/usr/bin/python3").is_file(),
        "Install bubblewrap and Python 3 to isolate the VPN desktop."
    );
    let mut args = [
        "--die-with-parent",
        "--unshare-net",
        "--unshare-pid",
        "--ro-bind",
        "/",
        "/",
        "--tmpfs",
        "/tmp",
        "--tmpfs",
        "/run",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--dir",
        "/tmp/home",
        "--setenv",
        "HOME",
        "/tmp/home",
        "--setenv",
        "XDG_CACHE_HOME",
        "/tmp/home",
        "--setenv",
        "XDG_CONFIG_HOME",
        "/tmp/home",
        "--unsetenv",
        "DBUS_SESSION_BUS_ADDRESS",
        "--ro-bind",
    ]
    .map(str::to_string)
    .to_vec();
    args.extend([relay.to_string_lossy().into_owned(), "/run/optinel".into()]);
    for folder in &options.shared_folders {
        let path = folder.path.canonicalize()?;
        ensure!(
            !path.starts_with("/run")
                && !path.starts_with("/proc")
                && !path.starts_with("/dev")
                && !path.starts_with("/sys")
                && path.parent().is_some(),
            "Select a regular shared folder for VPN desktops."
        );
        let path = path.to_string_lossy().into_owned();
        args.extend([
            if folder.read_only {
                "--ro-bind"
            } else {
                "--bind"
            }
            .into(),
            path.clone(),
            path,
        ]);
    }
    args.extend([
        "/usr/bin/python3".into(),
        "-I".into(),
        "-c".into(),
        include_str!("vpn_relay.py").into(),
        port.to_string(),
        helper
            .command
            .canonicalize()?
            .to_string_lossy()
            .into_owned(),
    ]);
    args.extend(helper.args.iter().cloned());
    Ok(HelperProcessConfig::new(
        "/usr/bin/bwrap".into(),
        args,
        helper.working_dir.clone(),
    ))
}
