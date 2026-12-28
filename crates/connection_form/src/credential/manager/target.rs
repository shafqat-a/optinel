use super::*;

#[derive(PartialEq, Eq)]
pub(super) struct Destination {
    pub protocol: &'static str,
    pub reference: CredentialReference,
    host: String,
    port: u16,
    pub via: Vec<String>,
}

fn address(host: &str, port: u16) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

impl Destination {
    pub(super) fn endpoint(&self) -> String {
        address(&self.host, self.port)
    }

    fn valid(&self) -> bool {
        valid_host(&self.host)
            && self.port > 0
            && self
                .via
                .iter()
                .all(|hop| optinel_passwords::valid_label(hop))
    }

    pub(super) fn from_connection(connection: &StoredConnection) -> Option<Self> {
        let mut hops = Vec::new();
        let (protocol, host, port, reference, proxy) = match connection.connection_type {
            ConnectionType::SshSftp => {
                let p = connection.to_ssh_params().ok()?;
                let r = p
                    .credential_reference
                    .filter(CredentialReference::is_manager_link)?;
                if let Some(jump) = p.jump_server {
                    hops.push(format!("Jump host  ·  {}", address(&jump.host, jump.port)));
                }
                if p.proxy_command.is_some_and(|s| !s.trim().is_empty()) {
                    hops.push("External proxy command".to_string());
                }
                ("SSH", p.host, p.port, r, p.proxy)
            }
            ConnectionType::Rdp | ConnectionType::Vnc => {
                let p = connection.to_remote_desktop_params().ok()?;
                let gateway = p.effective_rdp_settings().gateway;
                let r = p
                    .credential_reference
                    .filter(CredentialReference::is_manager_link)?;
                if gateway.mode != one_core::storage::RdpGatewayMode::Disabled {
                    hops.push(format!(
                        "RD Gateway  ·  {}",
                        gateway.hostname.unwrap_or_else(|| "Automatic".into())
                    ));
                }
                let kind = if connection.connection_type == ConnectionType::Rdp {
                    "RDP"
                } else {
                    "VNC"
                };
                (kind, p.host, p.port, r, p.proxy)
            }
            _ => return None,
        };
        if let Some(proxy) = proxy {
            hops.push(format!("Proxy  ·  {}", address(&proxy.host, proxy.port)));
        }
        Some(Self {
            protocol,
            reference,
            host,
            port,
            via: hops,
        })
    }
}

fn valid_host(name: &str) -> bool {
    name.len() <= 255
        && optinel_passwords::valid_label(name)
        && !name
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '/' | '\\' | '@'))
}

fn unchanged(
    selected: &StoredConnection,
    target: &Destination,
    current: &StoredConnection,
) -> Result<()> {
    ensure!(
        current.id == selected.id
            && current.credential_revision == selected.credential_revision
            && current.connection_type == selected.connection_type
            && Destination::from_connection(current).as_ref() == Some(target),
        "The saved destination or login changed. Reopen the connection."
    );
    selected
        .network_route()?
        .for_reopen(current.network_route()?)?;
    Ok(())
}

pub(super) fn validate(
    connection: &StoredConnection,
    target: &Destination,
    cx: &App,
) -> Result<()> {
    ensure!(
        target.valid(),
        "Check the destination address before connecting."
    );
    if let Some(id) = connection.id {
        let current = vpn::latest_connection(id, cx)?
            .ok_or_else(|| anyhow!("The saved connection was removed."))?;
        unchanged(connection, target, &current)?;
    }
    let route = connection.network_route()?;
    if !route.is_system() {
        vpn::validate_selection(connection, cx)?;
        let profiles = vpn::manager().snapshot();
        ensure!(
            route
                .context()
                .and_then(|id| profiles.find(id))
                .is_some_and(|p| optinel_passwords::valid_label(&p.name)),
            "Check the selected VPN in Connections."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ssh(id: i64, port: u16) -> StoredConnection {
        let params = serde_json::from_value(serde_json::json!({
            "host": "test.invalid",
            "port": port,
            "username": "",
            "auth_method": {"Password": {"password": ""}},
            "credential_reference": {
                "credential_id": 1,
                "credential_cloud_id": "local-1password-example",
                "username": true,
                "password": true,
                "private_key": false,
                "passphrase": false
            }
        }))
        .unwrap();
        let mut connection = StoredConnection::new_ssh("Example".into(), params, None);
        connection.id = Some(id);
        connection
    }

    #[test]
    fn approval_is_bound_to_one_saved_destination_and_revision() {
        let original = ssh(41, 22);
        let target = Destination::from_connection(&original).unwrap();
        assert!(unchanged(&original, &target, &original).is_ok());
        assert!(unchanged(&original, &target, &ssh(42, 22)).is_err());
        assert!(unchanged(&original, &target, &ssh(41, 2222)).is_err());
        let mut newer = original.clone();
        newer.credential_revision = Some(3);
        assert!(unchanged(&original, &target, &newer).is_err());
    }

    #[test]
    fn intermediaries_cannot_change_the_approval_prompt() {
        let mut target = Destination::from_connection(&ssh(41, 22)).unwrap();
        target.via.push("Proxy  ·  example.invalid:1080".to_owned());
        assert!(target.valid());
        for extra in ["a\nb", "proxy\u{2066}example", "host\u{2028}site"] {
            target.via[0] = extra.to_owned();
            assert!(!target.valid());
        }
    }

    #[test]
    fn address_prevents_ambiguous_or_multiline_destinations() {
        assert_eq!(address("::1", 22), "[::1]:22");
        for host in ["\nother", "user@127.0.0.1", "foo\u{202e}bar", "", "a b"] {
            assert!(!valid_host(host));
        }
        for host in ["test.invalid", "::1", "[::1]", "127.0.0.1"] {
            assert!(valid_host(host));
        }
    }
}
