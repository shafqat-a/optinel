use anyhow::{Context as _, Result, bail, ensure};
use std::{
    io,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::{TcpSocket, TcpStream},
    time::timeout,
};

use crate::{Route, Tunnel, sessions::Guard};

/// Retains a revocable shutdown handle only while the application owns the stream.
pub struct Stream {
    inner: TcpStream,
    _guard: Option<Guard>,
}

impl From<TcpStream> for Stream {
    fn from(inner: TcpStream) -> Self {
        Self {
            inner,
            _guard: None,
        }
    }
}

impl AsyncRead for Stream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for Stream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

pub async fn connect(route: Route, host: &str, port: u16) -> Result<Stream> {
    let tunnel = route.check_target(host, port)?;
    let result = open(&tunnel, route, host, port).await;
    if let Err(error) = &result {
        route.blocked(format!("{error:#}"));
    }
    result
}

async fn open(tunnel: &Tunnel, route: Route, host: &str, port: u16) -> Result<Stream> {
    tunnel.verify()?;
    let ips = tunnel.addresses(host).await?;
    let mut last = None;
    for ip in ips {
        route.check_target(host, port)?;
        match tunnel.dial(ip, port).await {
            Ok(inner) => {
                let socket = inner.into_std()?;
                let guard = route.register(socket.try_clone()?)?;
                return Ok(Stream {
                    inner: TcpStream::from_std(socket)?,
                    _guard: Some(guard),
                });
            }
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| {
        anyhow::anyhow!("The destination is outside this VPN’s allowed networks.")
    }))
}

impl Tunnel {
    #[cfg(target_os = "linux")]
    pub fn verify(&self) -> Result<()> {
        let name = &self.interface;
        ensure!(
            name.len() < 16
                && !name.is_empty()
                && name != "lo"
                && name != "."
                && name != ".."
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)),
            "This VPN has no usable tunnel device."
        );
        let device = std::path::Path::new("/sys/class/net").join(name);
        let index = std::fs::read_to_string(device.join("ifindex"))
            .context("The VPN interface disappeared.")?;
        let flags = std::fs::read_to_string(device.join("flags"))?;
        ensure!(
            index.trim().parse::<u32>()? == self.index
                && u32::from_str_radix(flags.trim().trim_start_matches("0x"), 16)? & 1 != 0,
            "The VPN interface is down or has changed."
        );
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub fn verify(&self) -> Result<()> {
        bail!("Per-session VPN routing requires Linux and NetworkManager.");
    }

    pub(crate) fn target(&self, ip: IpAddr, port: u16) -> Result<SocketAddr> {
        self.verify()?;
        ensure!(
            self.permits(ip),
            "This IP is outside the VPN’s allowed networks."
        );
        let mut addr = SocketAddr::new(ip, port);
        if let SocketAddr::V6(v6) = &mut addr
            && v6.ip().is_unicast_link_local()
        {
            v6.set_scope_id(self.index);
        }
        Ok(addr)
    }

    pub(crate) async fn dial(&self, ip: IpAddr, port: u16) -> Result<TcpStream> {
        let address = self.target(ip, port)?;
        let socket = if ip.is_ipv4() {
            TcpSocket::new_v4()?
        } else {
            TcpSocket::new_v6()?
        };
        #[cfg(target_os = "linux")]
        {
            socket
                .bind_device(Some(self.interface.as_bytes()))
                .context("Could not bind the socket to the VPN.")?;
            ensure!(
                socket.device()?.as_deref() == Some(self.interface.as_bytes()),
                "VPN socket binding failed."
            );
        }
        self.verify()?;
        let stream = timeout(Duration::from_secs(10), socket.connect(address))
            .await
            .context("The server did not respond through this VPN.")?
            .context("Could not reach this server through the selected VPN.")?;
        self.verify()?;
        stream.set_nodelay(true)?;
        Ok(stream)
    }

    pub async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>> {
        let host = host.trim().trim_matches(['[', ']']);
        if let Ok(ip) = host.parse() {
            ensure!(
                self.permits(ip),
                "The destination is outside this VPN’s allowed networks."
            );
            return Ok(vec![ip]);
        }
        self.verify()?;
        for &server in self.dns.iter().filter(|ip| self.permits(**ip)).take(3) {
            let (v4, v6) = tokio::join!(
                self.lookup(server, host, false),
                self.lookup(server, host, true)
            );
            let mut found: Vec<_> = v4
                .into_iter()
                .chain(v6)
                .flatten()
                .filter(|ip| self.permits(*ip))
                .take(8)
                .collect();
            found.dedup();
            if !found.is_empty() {
                return Ok(found);
            }
        }
        bail!(
            "VPN DNS returned no permitted address. Check this profile’s DNS and allowed networks."
        )
    }
}
