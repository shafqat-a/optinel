"""Control saved NetworkManager VPNs by identity, without editing their settings."""


def linkable(connection):
    return (connection and connection.get_connection_type() in ("wireguard", "vpn")
            and not connection.get_id().startswith(("Optinel · ", "Navop · ")))


def linked_connection(client, profile):
    connection = client.get_connection_by_uuid(profile["external"])
    require(linkable(connection) and matches_provider(profile, connection),
            "The system VPN is missing or its type changed. Edit this link in Optinel.")
    return connection


def linked_active(client, profile):
    saved = linked_connection(client, profile)
    active = [a for a in client.get_active_connections()
              if a.get_uuid() == profile["external"] and a.get_state() != NM.ActiveConnectionState.DEACTIVATED]
    require(len(active) <= 1, "Multiple copies of this VPN are active. Select one in NetworkManager.")
    if not active:
        return None
    connection = active[0].get_connection()
    require(connection and connection.get_path() == saved.get_path() and matches_provider(profile, connection),
            "The active VPN no longer matches the saved system VPN. Refresh and try again.")
    return active[0]


def linked_token(client, active):
    # ActiveConnection object paths can be reused when NetworkManager restarts.
    return client.get_dbus_name_owner() + active.get_path()


def start_linked(client, profile):
    connection = linked_connection(client, profile)
    current = linked_active(client, profile)
    if current:
        require(current.get_state() in (NM.ActiveConnectionState.ACTIVATING, NM.ActiveConnectionState.ACTIVATED),
                "The system VPN is still disconnecting. Try again shortly.")
        return
    # Activating a different saved WireGuard configuration on the same
    # interface would make NetworkManager replace the working tunnel.
    if profile["kind"] == "wire_guard":
        name = connection.get_interface_name()
        device = client.get_device_by_iface(name) if name else None
        require(not device or not device.get_active_connection(),
                "A different connection is using this WireGuard interface. Disconnect it first.")
    activate(client, profile, connection)


def stop_linked(client, profile, expected):
    current = linked_active(client, profile)
    if not current:
        return
    require(expected and linked_token(client, current) == expected,
            "The system VPN reconnected. Review the current connection before disconnecting.")
    deactivate(client, current)
