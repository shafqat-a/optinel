use super::*;
use optinel_mikrotik::Error;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
};

fn executable() -> Option<PathBuf> {
    let mut paths = vec![
        PathBuf::from("/usr/bin/winbox"),
        PathBuf::from("/usr/local/bin/WinBox"),
        PathBuf::from("/usr/local/bin/winbox"),
        PathBuf::from("/opt/WinBox/WinBox"),
        PathBuf::from("/Applications/WinBox.app/Contents/MacOS/WinBox"),
    ];
    if let Some(home) = std::env::home_dir() {
        for relative in [
            "app/WinBox",
            ".local/bin/WinBox",
            ".local/bin/winbox",
            "AppData/Local/MikroTik/WinBox/WinBox.exe",
        ] {
            paths.push(home.join(relative));
        }
    }
    #[cfg(target_os = "windows")]
    if let Some(folder) = std::env::var_os("ProgramFiles") {
        paths.push(PathBuf::from(folder).join("MikroTik/WinBox/WinBox.exe"));
    }
    paths.into_iter().find(|p| p.is_absolute() && p.is_file())
}

impl RouterTab {
    pub(super) fn winbox(&mut self, cx: &mut Context<Self>) {
        let target = match self.login.external(cx) {
            Ok(t) => t,
            Err(e) => return self.error(e, cx),
        };
        let Some(binary) = executable() else {
            self.error(Error::Invalid("WinBox is not installed in a supported location. Download it from mikrotik.com."),cx);
            return;
        };
        // WinBox accepts credentials on argv. Supply exactly one validated
        // address instead, leaving credentials and sign-in to WinBox.
        let child = Command::new(&binary)
            .arg(target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else {
            return self.error(Error::Invalid("Could not start WinBox."), cx);
        };
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        self.failed = false;
        self.message = Some("Opened WinBox with the router address only.".into());
        cx.notify();
    }
}
