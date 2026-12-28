use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    io::Write,
    net::IpAddr,
    path::Path,
    process::{Command, Stdio},
};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{Auth, Import, Kind, Profile, Tunnel};

const ADAPTER: &str = concat!(
    include_str!("../provider/profiles.py"),
    "\n",
    include_str!("../provider/network.py"),
    "\n",
    include_str!("../provider/signin.py"),
    "\n",
    include_str!("../provider/managed.py"),
    "\n",
    include_str!("../provider/ike.py"),
    "\n",
    include_str!("../provider/linked.py"),
    "\n",
    include_str!("../provider/client.py"),
    "\n",
    include_str!("../provider/lifecycle.py"),
    "\n",
    include_str!("../provider/main.py"),
);

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Link {
    pub uuid: Uuid,
    pub name: String,
    pub provider: String,
    pub preset: Option<Kind>,
}

impl Link {
    pub fn supports(&self, kind: Kind) -> bool {
        self.provider == kind.provider()
            && (!kind.enterprise() || kind == Kind::OpenConnect || self.preset == Some(kind))
    }
}

#[derive(Default, Deserialize)]
pub(crate) struct Report {
    pub available: Vec<String>,
    pub existing: Vec<Link>,
    pub rows: HashMap<Uuid, Observation>,
}

#[derive(Deserialize)]
pub(crate) struct Observation {
    pub state: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub activation: String,
    #[serde(default)]
    pub interface: String,
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub dns: Vec<IpAddr>,
}

impl Observation {
    pub fn tunnel(&self, profile: &Profile) -> Result<Tunnel> {
        ensure!(
            self.state == "up" && self.index != 0 && !self.activation.is_empty(),
            "The provider has no active tunnel."
        );
        let tunnel = Tunnel {
            profile: profile.id,
            activation: self.activation.clone(),
            interface: self.interface.clone(),
            index: self.index,
            networks: profile.allowed()?,
            dns: self.dns.clone(),
        };
        tunnel.verify()?;
        Ok(tunnel)
    }
}

#[derive(Default, Serialize)]
pub struct Secrets {
    pub primary: String,
    pub secondary: String,
}

impl Drop for Secrets {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.primary.zeroize();
        self.secondary.zeroize();
    }
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Request<'a> {
    Import {
        path: &'a Path,
    },
    Status {
        profiles: &'a [Profile],
    },
    Start {
        profile: &'a Profile,
        secrets: &'a Secrets,
    },
    Stop {
        profile: &'a Profile,
        activation: Option<&'a str>,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Reply<T> {
    Failure { error: String },
    Success { result: T },
}

/// The adapter is bundled into the executable. Configuration travels only
/// over the private pipe. Never expose stderr or input in an error message.
fn invoke<T: DeserializeOwned>(request: Request<'_>) -> Result<T> {
    ensure!(
        cfg!(target_os = "linux"),
        "The NetworkManager provider is available on Linux."
    );
    let bytes = Zeroizing::new(serde_json::to_vec(&request)?);
    let mut child = Command::new("/usr/bin/python3")
        .args(["-I", "-c", ADAPTER])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Install Python 3 and NetworkManager to use VPNs.")?;
    let written = child
        .stdin
        .take()
        .context("Could not send VPN settings.")?
        .write_all(&bytes);
    drop(bytes);
    let output = child.wait_with_output()?;
    ensure!(
        written.is_ok() && output.status.success(),
        "Cannot load the VPN provider. Check Python 3, python3-gi and gir1.2-nm-1.0."
    );
    match serde_json::from_slice::<Reply<T>>(&output.stdout)
        .map_err(|_| anyhow::anyhow!("The NetworkManager provider returned an invalid response."))?
    {
        Reply::Failure { error } => bail!("{error}"),
        Reply::Success { result } => Ok(result),
    }
}

pub(crate) fn status(profiles: &[Profile]) -> Result<Report> {
    invoke(Request::Status { profiles })
}

pub(crate) fn start(profile: &Profile, secrets: &Secrets) -> Result<()> {
    profile.validate()?;
    let _: serde_json::Value = invoke(Request::Start { profile, secrets })?;
    Ok(())
}

pub(crate) fn stop(profile: &Profile, activation: Option<&str>) -> Result<()> {
    let _: serde_json::Value = invoke(Request::Stop {
        profile,
        activation,
    })?;
    Ok(())
}

#[derive(Deserialize)]
struct Inspection {
    kind: Kind,
    gateway: String,
    #[serde(default)]
    identity: String,
    #[serde(default)]
    address: String,
    networks: String,
    dns: String,
    protocol: String,
    imported: Import,
}

pub fn import_profile(path: &Path, mut draft: Profile) -> Result<Profile> {
    let parsed: Inspection = invoke(Request::Import { path })?;
    ensure!(
        draft.kind == parsed.kind,
        "Choose the correct file type for this VPN."
    );
    if draft.name.trim().is_empty() {
        draft.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
    }
    draft.identity = parsed.identity;
    draft.address = parsed.address;
    draft.gateway = parsed.gateway;
    draft.protocol = parsed.protocol;
    draft.networks = parsed.networks;
    draft.dns = parsed.dns;
    draft.ca.clear();
    draft.external = None;
    draft.auth = if parsed.imported.password || parsed.imported.key_password {
        Auth::Ask
    } else {
        Auth::File
    };
    draft.imported = Some(parsed.imported);
    Ok(draft)
}
