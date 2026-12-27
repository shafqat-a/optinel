use crate::Error;
use std::{
    io::Read,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const POLL: Duration = Duration::from_millis(20);
const APPROVAL: Duration = Duration::from_secs(90);

#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub fn installed() -> bool {
    executable().is_ok()
}

fn executable() -> Result<&'static Path, Error> {
    // A downloaded portable app or workspace may contain a file named op.
    // Never look in the working directory, a profile or the inherited PATH.
    #[cfg(target_os = "macos")]
    let paths = ["/usr/local/bin/op", "/opt/homebrew/bin/op"];
    #[cfg(windows)]
    let paths = [
        r"C:\Program Files\1Password CLI\op.exe",
        r"C:\Program Files\1Password\op.exe",
    ];
    #[cfg(not(any(target_os = "macos", windows)))]
    let paths = ["/usr/bin/op", "/usr/local/bin/op"];
    paths
        .into_iter()
        .map(Path::new)
        .find(|p| p.is_file())
        .ok_or(Error::Missing)
}

struct Work<'a> {
    cancel: &'a Cancel,
    limit: usize,
    timeout: Duration,
}

type Bytes = Zeroizing<Vec<u8>>;

pub(crate) fn request(args: &[&str], limit: usize, cancel: &Cancel) -> Result<Bytes, Error> {
    run(
        executable()?,
        args,
        Work {
            cancel,
            limit,
            timeout: APPROVAL,
        },
    )
}

fn launch(binary: &Path, args: &[&str]) -> Result<Child, Error> {
    let mut cmd = Command::new(binary);
    // Use desktop app authentication. In particular, never pick up OP_SESSION,
    // OP_CONNECT, service tokens, config paths or debug flags from a terminal.
    cmd.env_clear().env("OP_CACHE", "false");
    for name in [
        "HOME",
        "USER",
        "LOGNAME",
        "LANG",
        "XDG_CONFIG_HOME",
        "XDG_RUNTIME_DIR",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "DBUS_SESSION_BUS_ADDRESS",
        "XAUTHORITY",
        "SystemRoot",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
    ] {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
    #[cfg(unix)]
    cmd.env("PATH", "/usr/bin:/bin");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Error::Unavailable)
}

fn run(binary: &Path, args: &[&str], work: Work<'_>) -> Result<Bytes, Error> {
    if work.cancel.cancelled() {
        return Err(Error::Cancelled);
    }
    let mut child = launch(binary, args)?;
    let result = collect(&mut child, work);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn collect(child: &mut Child, work: Work<'_>) -> Result<Bytes, Error> {
    let stdout = child.stdout.take().ok_or(Error::Unavailable)?;
    let (tx, rx) = mpsc::sync_channel(1);
    let max = work.limit;
    // Drain the pipe concurrently. A large response must never deadlock the
    // process, bypass the byte cap or leave a desktop prompt after cancellation.
    thread::Builder::new()
        .name("1password-output".into())
        .spawn(move || {
            let _ = tx.send(read_output(stdout, max));
        })
        .map_err(|_| Error::Unavailable)?;
    let started = Instant::now();
    let mut output = None;
    loop {
        if work.cancel.cancelled() {
            return Err(Error::Cancelled);
        }
        if started.elapsed() >= work.timeout {
            return Err(Error::Timeout);
        }
        if output.is_none() {
            match rx.recv_timeout(POLL) {
                Ok(result) => output = Some(result?),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Error::Unavailable),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
            }
        }
        if let Some(status) = child.try_wait().map_err(|_| Error::Unavailable)? {
            return if status.success() {
                output.ok_or(Error::Unavailable)
            } else {
                Err(Error::Unavailable)
            };
        }
        thread::sleep(POLL);
    }
}

fn read_output(stdout: impl Read, limit: usize) -> Result<Bytes, Error> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(limit + 1));
    stdout
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unavailable)?;
    if bytes.len() > limit {
        return Err(Error::Invalid);
    }
    Ok(bytes)
}

#[cfg(all(test, unix))]
mod tests;
