use anyhow::{Result, bail, ensure};
use optinel_vpn::Route;
use serde::Deserialize;
use serde_json::Value;

use super::{ConnectionType, RdpGatewayMode, StoredConnection};

#[derive(Deserialize)]
struct Policy {
    #[serde(default)]
    network_route: Route,
}

impl StoredConnection {
    /// Read only the policy, without resolving or decrypting credentials.
    pub fn network_route(&self) -> Result<Route> {
        match self.connection_type {
            ConnectionType::SshSftp | ConnectionType::Rdp | ConnectionType::Vnc => {
                Ok(serde_json::from_str::<Policy>(&self.params)?.network_route)
            }
            _ => Ok(Route::System),
        }
    }

    pub fn with_network_route(&self, route: Route) -> Result<Self> {
        ensure!(
            matches!(
                self.connection_type,
                ConnectionType::SshSftp | ConnectionType::Rdp | ConnectionType::Vnc
            ),
            "Only remote connections support VPN routes."
        );
        let mut copy = self.clone();
        let mut value: Value = serde_json::from_str(&copy.params)?;
        let Some(params) = value.as_object_mut() else {
            bail!("Invalid remote connection settings.")
        };
        if route.is_system() {
            params.remove("network_route");
        } else {
            params.insert("network_route".into(), serde_json::to_value(route)?);
        }
        copy.params = serde_json::to_string(&value)?;
        Ok(copy)
    }

    /// Determine the actual network peer, including proxy or jump settings.
    pub fn vpn_target(&self) -> Result<(String, u16)> {
        match self.connection_type {
            ConnectionType::SshSftp => {
                let params = self.to_ssh_params()?;
                ensure!(
                    params
                        .proxy_command
                        .as_ref()
                        .is_none_or(|c| c.trim().is_empty()),
                    "External ProxyCommand cannot be restricted to a VPN. Use a jump server or a built-in proxy."
                );
                ensure!(
                    params.ftp_params().is_none(),
                    "FTP uses a separate network connection. Choose SFTP or SCP for a VPN session."
                );
                if let Some(proxy) = params.proxy {
                    return Ok((proxy.host, proxy.port));
                }
                if let Some(jump) = params.jump_server {
                    return Ok((jump.host, jump.port));
                }
                Ok((params.host, params.port))
            }
            ConnectionType::Rdp => {
                let params = self.to_remote_desktop_params()?;
                ensure!(
                    params.effective_rdp_settings().gateway.mode == RdpGatewayMode::Disabled,
                    "Disable the separate RD Gateway before routing this desktop through a VPN."
                );
                if let Some(proxy) = params.proxy {
                    return Ok((proxy.host, proxy.port));
                }
                Ok((params.host, params.port))
            }
            _ => bail!("VPN session routing is available for SSH and RDP."),
        }
    }
}
