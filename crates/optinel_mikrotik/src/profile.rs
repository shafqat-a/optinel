use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv6Addr};
use uuid::Uuid;

pub const WINBOX_PORT: u16 = 8291;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub enum Protocol {
    #[default]
    Rest,
    ApiSsl,
}

impl Protocol {
    pub fn port(self) -> u16 {
        match self {
            Self::Rest => 443,
            Self::ApiSsl => 8729,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rest => "REST · HTTPS",
            Self::ApiSsl => "API-SSL",
        }
    }
}

/// Only connection settings. A login secret is supplied separately at connect time.
#[derive(Clone, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub host: String,
    pub username: String,
    pub port: u16,
    pub protocol: Protocol,
    pub vpn: Option<Uuid>,
    pub ca: String,
    pub winbox_port: u16,
}

impl Profile {
    pub fn new(host: &str, username: &str) -> Result<Self> {
        let host = normalized(host.trim())?;
        let profile = Self {
            id: Uuid::new_v4(),
            name: host.chars().take(96).collect(),
            host,
            username: username.trim().into(),
            port: Protocol::Rest.port(),
            protocol: Protocol::Rest,
            vpn: None,
            ca: String::new(),
            winbox_port: WINBOX_PORT,
        };
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<()> {
        if normalized(&self.host)? != self.host {
            return Err(Error::Address);
        }
        if self.port == 0 || self.winbox_port == 0 {
            return Err(Error::Port);
        }
        if !valid_text(&self.username, 128) || self.username.contains(':') {
            return Err(Error::Username);
        }
        if !valid_text(&self.name, 96) {
            return Err(Error::Name);
        }
        if !self.ca.is_empty()
            && (!valid_text(&self.ca, 4096) || !std::path::Path::new(&self.ca).is_absolute())
        {
            return Err(Error::Ca);
        }
        Ok(())
    }

    /// A required VPN can only be changed by explicitly saving the profile.
    pub fn allows_route(&self, requested: Option<Uuid>) -> bool {
        self.vpn.is_none() || self.vpn == requested
    }

    pub fn authority(&self) -> String {
        authority(&self.host, self.port)
    }

    pub fn winbox_address(&self) -> Result<String> {
        if self.vpn.is_some() {
            return Err(Error::ExternalRoute);
        }
        self.validate()?;
        Ok(authority(&self.host, self.winbox_port))
    }

    pub fn same_login_target(&self, other: &Self) -> bool {
        self.host == other.host
            && self.port == other.port
            && self.protocol == other.protocol
            && self.username == other.username
            && self.ca == other.ca
            && self.vpn == other.vpn
    }
}

fn valid_text(value: &str, limit: usize) -> bool {
    !value.is_empty()
        && value.trim() == value
        && value.chars().count() <= limit
        && !value.chars().any(char::is_control)
}

fn authority(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

fn normalized(raw: &str) -> Result<String> {
    let host = match raw.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        Some(addr) if addr.parse::<Ipv6Addr>().is_ok() => addr,
        _ => raw,
    };
    if let Ok(ip) = host.parse::<IpAddr>() {
        if ip.is_multicast() || ip.is_unspecified() {
            return Err(Error::Address);
        }
        return Ok(ip.to_string());
    }
    if host.len() > 253
        || !host.bytes().any(|b| b.is_ascii_alphabetic())
        || !host.split('.').all(valid_label)
    {
        return Err(Error::Address);
    }
    Ok(host.to_ascii_lowercase())
}

fn valid_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
