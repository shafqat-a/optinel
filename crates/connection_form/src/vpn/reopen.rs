//! Check the saved rule on both sides of interactive VPN sign-in.
use super::*;
use one_core::storage::{ConnectionRepository, traits::Repository as _};

pub fn latest_connection(id: i64, cx: &App) -> anyhow::Result<Option<StoredConnection>> {
    let storage = cx
        .try_global::<GlobalStorageState>()
        .ok_or_else(|| anyhow::anyhow!("Global storage is unavailable"))?;
    let repository = storage
        .storage
        .get::<ConnectionRepository>()
        .ok_or_else(|| anyhow::anyhow!("ConnectionRepository not found"))?;
    repository.get(id)
}

pub fn validate_selection(selected: &StoredConnection, cx: &App) -> anyhow::Result<()> {
    let route = selected.network_route()?;
    anyhow::ensure!(route.ticket().is_some(), "A new VPN session is required.");
    if let Some(id) = selected.id {
        let current = latest_connection(id, cx)?
            .ok_or_else(|| anyhow::anyhow!("The saved connection was removed."))?;
        anyhow::ensure!(
            current.connection_type == selected.connection_type,
            "The saved connection type changed. Reopen the connection."
        );
        route.for_reopen(current.network_route()?)?;
        // With a proxy, the VPN peer can stay the same while the desktop
        // behind it changes during sign-in. Check both addresses.
        if selected.connection_type == one_core::storage::ConnectionType::Rdp {
            let old = selected.to_remote_desktop_params()?;
            let new = current.to_remote_desktop_params()?;
            anyhow::ensure!(
                old.host == new.host && old.port == new.port,
                "The saved desktop address changed. Reopen the connection."
            );
        }
        anyhow::ensure!(
            current.vpn_target()? == selected.vpn_target()?,
            "The connection destination changed. Reopen the connection."
        );
    }
    Ok(())
}
