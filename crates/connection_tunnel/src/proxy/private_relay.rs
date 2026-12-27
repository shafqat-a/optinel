//! A private Unix socket links the isolated desktop helper to the bound
//! transport. No TCP listener is created in the host's network namespace.
use std::{fs::DirBuilder, io, os::unix::fs::DirBuilderExt, os::unix::net::UnixListener, thread};

use tokio::sync::oneshot;

use super::{ProxyConnectConfig, ProxyTunnel, forward_connection};

pub(super) fn start(proxy: ProxyConnectConfig, host: String, port: u16) -> io::Result<ProxyTunnel> {
    let dir = std::path::Path::new("/tmp").join(format!("optinel-{}", optinel_vpn::Uuid::new_v4()));
    DirBuilder::new().mode(0o700).create(&dir)?;
    let (shutdown_tx, mut shutdown_rx) = oneshot::channel();
    let mut tunnel = ProxyTunnel {
        private_dir: Some(dir.clone()),
        // Only used inside a fresh, private loopback namespace.
        local_addr: ([127, 0, 0, 1], 44115).into(),
        shutdown_tx: Some(shutdown_tx),
        worker: None,
    };
    let socket = UnixListener::bind(dir.join("relay"))?;
    socket.set_nonblocking(true)?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let listener = {
        let _enter = rt.enter();
        tokio::net::UnixListener::from_std(socket)?
    };
    tunnel.worker = Some(
        thread::Builder::new()
            .name("optinel-private-relay".into())
            .spawn(move || {
                rt.block_on(async move {
            loop {
                tokio::select! {
                    _ = &mut shutdown_rx => break,
                    accepted = listener.accept() => {
                        let Ok((stream, _)) = accepted else { break };
                        tokio::spawn(forward_connection(stream, proxy.clone(), host.clone(), port));
                    }
                }
            }
        })
            })?,
    );
    Ok(tunnel)
}
