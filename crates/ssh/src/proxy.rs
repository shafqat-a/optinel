use anyhow::{Context as _, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use optinel_vpn::{Route, Stream};
use rust_i18n::t;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use tokio_socks::tcp::Socks5Stream;

use crate::{ProxyConnectConfig, ProxyType};

impl ProxyType {
    pub fn vpn(self) -> Option<Route> {
        match self {
            Self::Vpn(route) | Self::VpnHttp(route) | Self::VpnSocks5(route) => Some(route),
            Self::Socks5 | Self::Http => None,
        }
    }
}

impl ProxyConnectConfig {
    /// Preserve the proxy's own address and credentials when a VPN is also
    /// required. A direct VPN stream has no proxy endpoint or credentials.
    pub fn routed(route: Route, proxy: Option<Self>) -> Option<Self> {
        if route.is_system() {
            return proxy;
        }
        let Some(mut proxy) = proxy else {
            return Some(Self {
                proxy_type: ProxyType::Vpn(route),
                host: String::new(),
                port: 0,
                username: None,
                password: None,
            });
        };
        proxy.proxy_type = match proxy.proxy_type {
            ProxyType::Socks5 | ProxyType::VpnSocks5(_) => ProxyType::VpnSocks5(route),
            ProxyType::Http | ProxyType::VpnHttp(_) => ProxyType::VpnHttp(route),
            ProxyType::Vpn(_) => ProxyType::Vpn(route),
        };
        Some(proxy)
    }
}

pub async fn connect_via_proxy(
    proxy: &ProxyConnectConfig,
    target_host: &str,
    target_port: u16,
) -> Result<Stream> {
    let socket = match proxy.proxy_type {
        ProxyType::Vpn(route) => return optinel_vpn::connect(route, target_host, target_port).await,
        ProxyType::VpnHttp(route) | ProxyType::VpnSocks5(route) => {
            optinel_vpn::connect(route, &proxy.host, proxy.port).await?
        }
        _ => TcpStream::connect((proxy.host.as_str(), proxy.port))
            .await
            .context("Proxy connection failed")?
            .into(),
    };
    let target = (target_host, target_port);
    if matches!(
        proxy.proxy_type,
        ProxyType::Socks5 | ProxyType::VpnSocks5(_)
    ) {
        let stream = if let Some(username) = &proxy.username {
            Socks5Stream::connect_with_password_and_socket(
                socket,
                target,
                username,
                proxy.password.as_deref().unwrap_or_default(),
            )
            .await
        } else {
            Socks5Stream::connect_with_socket(socket, target).await
        }
        .map_err(|e| {
            anyhow::anyhow!(t!("Ssh.socks5_proxy_connect_failed", error = e).to_string())
        })?;
        return Ok(stream.into_inner());
    }
    http_connect(socket, proxy, target_host, target_port).await
}

async fn http_connect(
    mut stream: Stream,
    proxy: &ProxyConnectConfig,
    host: &str,
    port: u16,
) -> Result<Stream> {
    ensure!(
        !host.chars().any(|c| c.is_control() || c.is_whitespace()),
        "Invalid HTTP CONNECT target."
    );
    let target = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if let Some(username) = &proxy.username {
        let password = proxy.password.as_deref().unwrap_or_default();
        let auth = STANDARD.encode(format!("{username}:{password}"));
        request.push_str(&format!("Proxy-Authorization: Basic {auth}\r\n"));
    }
    request.push_str("\r\n");
    stream.write_all(request.as_bytes()).await?;
    // Never buffer bytes of the following SSH banner or RDP handshake.
    let mut headers = Vec::new();
    while !headers.ends_with(b"\r\n\r\n") {
        ensure!(headers.len() < 16384, "HTTP CONNECT response too large.");
        headers.push(stream.read_u8().await?);
    }
    let status = headers.split(|c| *c == b'\n').next().unwrap_or_default();
    let mut fields = status.split(|&b| b == b' ');
    ensure!(
        fields.next().is_some_and(|f| f.starts_with(b"HTTP/")) && fields.next() == Some(b"200"),
        "HTTP proxy refused the CONNECT request."
    );
    Ok(stream)
}
