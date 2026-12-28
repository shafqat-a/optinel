"""NetworkManager operations. Only app-defined VPNs use volatile settings."""
import subprocess
import tempfile
import time


def is_tunnel(link):
    kind=link.get("linkinfo",{}).get("info_kind","")
    return kind in ("wireguard","tun","xfrm","ovpn","ovpn-dco") or link.get("link_type")=="ppp"


def ip_json(*args):
    data=subprocess.run(["/usr/sbin/ip","-j","-d",*args],capture_output=True,timeout=3,check=True)
    return json.loads(data.stdout)


def provider_of(setting):
    if not setting:
        return None
    if setting.get_connection_type()=="wireguard":
        return "wireguard"
    vpn=setting.get_setting_vpn()
    if vpn:
        return vpn.get_service_type().split(".")[-1]
    return None


def preset_of(setting):
    if provider_of(setting) != "openconnect":
        return None
    protocol = setting.get_setting_vpn().get_data_item("protocol") or "anyconnect"
    return next((kind for kind, proto in PRESETS.items() if protocol == proto), None)


def matches_provider(profile, setting):
    if provider_of(setting) != service(profile):
        return False
    if profile["kind"] in PRESETS:
        return profile["kind"] == preset_of(setting)
    if profile["kind"] == "open_connect" and not profile.get("external"):
        return setting.get_setting_vpn().get_data_item("protocol") == profile["protocol"]
    return True


def active_for(client,p):
    uid=activation_id(p)
    return next((a for a in client.get_active_connections() if a.get_uuid()==uid),None)


def compatible_device(profile, link):
    kind = link.get("linkinfo", {}).get("info_kind")
    if profile["kind"] == "wire_guard":
        return kind == "wireguard"
    if profile["kind"] == "ikev2":
        return kind == "xfrm"
    if profile["kind"] in ("l2tp", "sstp"):
        return link.get("link_type") == "ppp"
    if profile["kind"] == "open_vpn" and kind in ("ovpn", "ovpn-dco"):
        return True
    return kind == "tun" and link.get("linkinfo", {}).get("info_data", {}).get("type") != "tap"


def verify_routes(p, device, addresses):
    # A positive D-Bus activation alone does not identify a usable data path.
    # Check installed kernel policy, including PPP units chosen late by pppd.
    name = device["ifname"]
    table = str(route_table(p))
    if p["kind"] == "ikev2":
        check_ike_routes(name, table)
    versions = {ipaddress.ip_address(a["local"]).version for a in device.get("addr_info", [])
                if a.get("local") in addresses}
    verified = False
    for version in versions:
        nets = set(scoped_networks(p, version))
        if not nets:
            continue
        try:
            rules = ip_json(f"-{version}", "rule", "show")
            entries = ip_json(f"-{version}", "route", "show", "table", table)
        except (subprocess.SubprocessError, OSError, ValueError):
            raise ProfileError("VPN routing table missing. Reconnect to verify the route.") from None
        targets = [r for r in rules if str(r.get("table")) == table]
        require(targets and all(r.get("oif") == name for r in targets),
                "VPN interface changed or its routing rule is missing. Reconnect the VPN.")
        routes = {ipaddress.ip_network(e["dst"], strict=False) for e in entries
                  if e.get("dev") == name and e.get("dst") not in (None, "default")
                  and e.get("type", "unicast") == "unicast"}
        require(nets.issubset(routes), "The VPN cannot reach all allowed networks. Check the route.")
        verified = True
    require(verified, "No tunnel address matches the allowed network families.")


def observe(p,active,links):
    require(matches_provider(p, active.get_connection()), "This connection no longer matches its VPN type.")
    configs=[c for c in (active.get_ip4_config(),active.get_ip6_config()) if c]
    addresses={addr.get_address() for config in configs for addr in config.get_addresses()}
    devices={dev.get_ip_iface() for dev in active.get_devices()}
    if p["kind"]=="wire_guard":
        settings=active.get_connection()
        for ip in (settings.get_setting_ip4_config(),settings.get_setting_ip6_config()):
            if ip:
                addresses.update(ip.get_address(i).get_address() for i in range(ip.get_num_addresses()))
    matches=[]
    for link in links:
        if not is_tunnel(link) or "UP" not in link.get("flags",[]):
            continue
        name=link["ifname"]
        if not compatible_device(p, link):
            continue
        if not p.get("external") and device_name(p) and name!=device_name(p):
            continue
        if p["kind"]=="wire_guard" and name not in devices:
            continue
        if not addresses.intersection(a.get("local") for a in link.get("addr_info",[])):
            continue
        matches.append(link)
    require(len(matches)==1, "No unique active tunnel device matches the VPN. Check the provider or reconnect.")
    device=matches[0]
    if not p.get("external"):
        verify_routes(p, device, addresses)
    dns=parts(p["dns"]) or [addr for config in configs for addr in config.get_nameservers()]
    return {"activation":active.get_path(),"interface":device["ifname"],
            "index":device["ifindex"],"dns":dns}


def status(client,profiles):
    available = {"wireguard"} if client else set()
    if client:
        available.update(p.get_service().split(".")[-1] for p in NM.VpnPluginInfo.list_load())
        if "strongswan" in available and isolated_ike():
            available.add("strongswan-isolated")
    existing=[]
    managed={activation_id(p) for p in profiles if not p.get("external")}
    for conn in (client.get_connections() if client else []):
        kind=provider_of(conn)
        if kind and conn.get_uuid() not in managed and linkable(conn):
            existing.append({"uuid": conn.get_uuid(), "provider": kind, "name": conn.get_id(),
                             "preset": preset_of(conn)})
    rows={}
    links=ip_json("address","show") if profiles else []
    network_info.cache_clear()
    for p in profiles:
        if p["kind"] in MANAGED:
            rows[p["id"]] = managed_status(p, links)
            continue
        if not client:
            rows[p["id"]] = {"state":"unavailable", "reason":"NetworkManager is not running."}
            continue
        try:
            active = linked_active(client, p) if p.get("external") else active_for(client, p)
        except ProfileError as error:
            rows[p["id"]] = {"state":"unavailable", "reason":str(error)}
            continue
        if not active:
            continue
        value={"state":"starting"}
        state=active.get_state()
        if state==NM.ActiveConnectionState.ACTIVATED:
            try:
                value.update(observe(p,active,links))
                value["state"]="up"
            except ProfileError as error:
                value={"state":"unusable","reason":str(error)}
        elif state in (NM.ActiveConnectionState.DEACTIVATED,NM.ActiveConnectionState.DEACTIVATING):
            value={"state":"stopping"}
        if p.get("external"):
            value["activation"] = linked_token(client, active)
        rows[p["id"]]=value
    return {"available":sorted(available),"existing":existing,"rows":rows}
