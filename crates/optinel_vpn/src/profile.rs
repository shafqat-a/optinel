use std::net::IpAddr;

use anyhow::{Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ipnet::IpNet;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    WireGuard,
    OpenVpn,
    L2tp,
    Ikev2,
    Sstp,
    AnyConnect,
    GlobalProtect,
    Pulse,
    Fortinet,
    OpenConnect,
    Tailscale,
    ZeroTier,
}

impl Kind {
    pub const ALL: [Self; 12] = [
        Self::WireGuard,
        Self::OpenVpn,
        Self::L2tp,
        Self::Ikev2,
        Self::Sstp,
        Self::AnyConnect,
        Self::GlobalProtect,
        Self::Pulse,
        Self::Fortinet,
        Self::OpenConnect,
        Self::Tailscale,
        Self::ZeroTier,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WireGuard => "WireGuard",
            Self::OpenVpn => "OpenVPN",
            Self::L2tp => "L2TP/IPsec",
            Self::Ikev2 => "IKEv2/IPsec",
            Self::Sstp => "SSTP",
            Self::AnyConnect => "Cisco AnyConnect",
            Self::GlobalProtect => "GlobalProtect",
            Self::Pulse => "Ivanti / Pulse",
            Self::Fortinet => "Fortinet SSL VPN",
            Self::OpenConnect => "OpenConnect",
            Self::Tailscale => "Tailscale",
            Self::ZeroTier => "ZeroTier",
        }
    }

    pub fn provider(self) -> &'static str {
        match self {
            Self::WireGuard => "wireguard",
            Self::OpenVpn => "openvpn",
            Self::L2tp => "l2tp",
            Self::Ikev2 => "strongswan",
            Self::Sstp => "sstp",
            Self::Tailscale => "tailscale",
            Self::ZeroTier => "zerotier",
            _ => "openconnect",
        }
    }

    pub fn enterprise(self) -> bool {
        self.provider() == "openconnect"
    }

    pub fn managed(self) -> bool {
        matches!(self, Self::Tailscale | Self::ZeroTier)
    }

    pub fn importer(self) -> Option<&'static str> {
        match self {
            Self::WireGuard => Some("conf"),
            Self::OpenVpn => Some("ovpn"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Auth {
    #[default]
    Ask,
    Keychain,
    File,
    Provider,
}

/// Reference to an explicitly reviewed configuration. Private keys, PEM
/// blocks and other file contents are never copied to the profile database.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct Import {
    pub path: String,
    pub digest: String,
    pub summary: String,
    pub password: bool,
    pub key_password: bool,
}

#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: Uuid,
    pub revision: u64,
    pub name: String,
    pub kind: Kind,
    pub gateway: String,
    pub username: String,
    pub identity: String,
    pub address: String,
    pub ca: String,
    pub protocol: String,
    pub networks: String,
    pub dns: String,
    pub auth: Auth,
    pub credential: Option<i64>,
    pub secondary: Option<i64>,
    pub imported: Option<Import>,
    pub external: Option<Uuid>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            revision: 0,
            name: String::new(),
            kind: Kind::default(),
            gateway: String::new(),
            username: String::new(),
            identity: String::new(),
            address: String::new(),
            ca: String::new(),
            protocol: "udp".into(),
            networks: String::new(),
            dns: String::new(),
            auth: Auth::Ask,
            credential: None,
            secondary: None,
            imported: None,
            external: None,
        }
    }
}

impl Profile {
    /// Linked NetworkManager profiles and overlay clients own their lifetime.
    pub fn external_control(&self) -> bool {
        self.external.is_some() || self.kind.managed()
    }

    pub fn allowed(&self) -> Result<Vec<IpNet>> {
        let nets = parts(&self.networks)
            .map(|s| {
                s.parse().map_err(|_| {
                    anyhow::anyhow!("Enter allowed networks in CIDR format, such as 10.20.0.0/16.")
                })
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            !nets.is_empty() && nets.len() <= 128,
            "Enter 1 to 128 allowed networks."
        );
        Ok(nets)
    }

    pub fn servers(&self) -> Result<Vec<IpAddr>> {
        let servers = parts(&self.dns)
            .map(|s| {
                s.parse()
                    .map_err(|_| anyhow::anyhow!("Use IP addresses for VPN DNS servers."))
            })
            .collect::<Result<Vec<IpAddr>>>()?;
        let nets = self.allowed()?;
        ensure!(
            servers.len() <= 3
                && servers.iter().all(|ip| !ip.is_unspecified()
                    && !ip.is_loopback()
                    && !ip.is_multicast()
                    && nets.iter().any(|net| net.contains(ip))),
            "Use up to three DNS servers inside this VPN’s allowed networks."
        );
        Ok(servers)
    }

    pub fn primary_label(&self) -> Option<&'static str> {
        if self.external.is_some()
            || self.kind.managed()
            || (self.kind.enterprise() && self.auth == Auth::Provider)
        {
            return None;
        }
        match (self.kind, self.imported.as_ref()) {
            (Kind::WireGuard, Some(_)) => None,
            (Kind::WireGuard, None) => Some("Private key"),
            (Kind::OpenVpn, Some(file)) if !file.password => None,
            _ => Some("Password"),
        }
    }

    pub fn secondary_label(&self) -> Option<&'static str> {
        if self.external.is_some() {
            return None;
        }
        match self.kind {
            Kind::L2tp => Some("IPsec pre-shared key"),
            Kind::OpenVpn if self.imported.as_ref().is_some_and(|f| f.key_password) => {
                Some("Client key passphrase")
            }
            _ => None,
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_nil() && !self.name.trim().is_empty() && self.name.chars().count() <= 80,
            "Enter a profile name of up to 80 characters."
        );
        for text in [
            &self.name,
            &self.gateway,
            &self.username,
            &self.identity,
            &self.address,
            &self.ca,
            &self.protocol,
        ] {
            ensure!(
                !text.chars().any(char::is_control) && text.len() <= 4096,
                "Remove control characters or shorten the field."
            );
        }
        self.servers()?;
        ensure!(
            self.imported.is_none() || self.kind.importer().is_some(),
            "This VPN type does not support imported credentials."
        );
        ensure!(
            self.auth == Auth::Keychain || (self.credential.is_none() && self.secondary.is_none()),
            "Clear saved keys before switching sign-in methods."
        );
        if let Some(id) = self.external {
            ensure!(
                !id.is_nil() && self.imported.is_none() && !self.kind.managed(),
                "Choose an existing system VPN."
            );
            return Ok(());
        }
        if self.kind == Kind::ZeroTier {
            ensure!(
                self.gateway.len() == 16 && self.gateway.bytes().all(|b| b.is_ascii_hexdigit()),
                "Enter the 16-digit ZeroTier network ID."
            );
            ensure!(
                self.identity.is_empty()
                    || (self.identity.len() == 10
                        && self.identity.bytes().all(|b| b.is_ascii_hexdigit())),
                "Use the 10-digit hexadecimal ZeroTier node ID or leave it empty."
            );
        } else {
            self.validate_gateway()?;
        }
        if self.kind == Kind::WireGuard {
            ensure!(
                STANDARD
                    .decode(&self.identity)
                    .is_ok_and(|key| key.len() == 32 && key.iter().any(|&v| v != 0)),
                "Enter a valid WireGuard peer public key."
            );
            ensure!(
                parts(&self.address).count() > 0
                    && parts(&self.address).all(|s| s.parse::<IpNet>().is_ok()),
                "Enter your tunnel address including its prefix length."
            );
        } else if self.kind == Kind::OpenVpn {
            ensure!(
                matches!(self.protocol.as_str(), "udp" | "tcp"),
                "Choose UDP or TCP."
            );
            ensure!(
                self.imported.is_some() || !self.ca.trim().is_empty(),
                "Select a CA certificate or import an OpenVPN profile."
            );
        } else if self.kind == Kind::OpenConnect {
            ensure!(
                ["anyconnect", "gp", "pulse", "nc", "f5", "fortinet", "array"]
                    .contains(&self.protocol.as_str()),
                "Select a supported OpenConnect protocol."
            );
        }
        if self.primary_label() == Some("Password") {
            ensure!(!self.username.trim().is_empty(), "Enter the VPN username.");
        }
        if self.auth == Auth::Keychain {
            ensure!(
                self.primary_label().is_none() || self.credential.is_some_and(|id| id > 0),
                "Choose a Keychain entry for the VPN."
            );
            ensure!(
                self.secondary_label().is_none() || self.secondary.is_some_and(|id| id > 0),
                "Choose a separate Keychain entry for the second secret."
            );
            ensure!(
                self.secondary.is_none() || self.secondary != self.credential,
                "Use separate Keychain entries for the two credentials."
            );
        } else if self.primary_label().is_some() || self.secondary_label().is_some() {
            ensure!(
                self.auth == Auth::Ask,
                "Choose Ask when connecting or Keychain."
            );
        }
        Ok(())
    }

    fn validate_gateway(&self) -> Result<()> {
        let gateway = self.gateway.trim();
        let (host, port) = if gateway.parse::<IpAddr>().is_ok() {
            (gateway, None)
        } else if let Some((host, port)) = gateway.rsplit_once(':') {
            let port = port.parse::<u16>().ok().filter(|p| *p > 0);
            ensure!(port.is_some(), "Use a port from 1 to 65535.");
            (host.trim_matches(['[', ']']), port)
        } else {
            (gateway, None)
        };
        let valid = host.parse::<IpAddr>().is_ok()
            || (host.len() <= 253
                && host.split('.').all(|s| {
                    !s.is_empty()
                        && s.len() <= 63
                        && !s.starts_with('-')
                        && !s.ends_with('-')
                        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                }));
        ensure!(
            valid,
            "Enter a hostname or IP without a URL, path or credentials."
        );
        if self.kind == Kind::WireGuard {
            ensure!(
                port.is_some(),
                "Include the WireGuard port, for example vpn.example.org:51820."
            );
        }
        if matches!(self.kind, Kind::L2tp | Kind::Ikev2 | Kind::Tailscale) {
            ensure!(
                port.is_none(),
                "Enter the network name or gateway without a port."
            );
        }
        Ok(())
    }
}

fn parts(s: &str) -> impl Iterator<Item = &str> {
    s.split([',', ' ', '\n', ';', '\t'])
        .filter(|s| !s.is_empty())
}
