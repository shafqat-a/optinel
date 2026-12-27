"""Build a user-only, volatile NetworkManager connection without shell commands."""
import pwd
import socket
from urllib.parse import quote
import gi

gi.require_version("NM", "1.0")
from gi.repository import NM, GLib

SERVICES = {"wire_guard":"wireguard","open_vpn":"openvpn","ikev2":"strongswan","l2tp":"l2tp",
            "sstp":"sstp","tailscale":"tailscale","zero_tier":"zerotier"}
PRESETS = {"any_connect":"anyconnect","global_protect":"gp","pulse":"pulse","fortinet":"fortinet"}


def service(profile):
    return SERVICES.get(profile["kind"],"openconnect")


def activation_id(profile):
    if profile.get("external"):
        return profile["external"]
    # Keep the original UUID namespace so a running tunnel survives the app rename.
    return str(uuid.uuid5(uuid.UUID(profile["id"]), f"navop-{profile['revision']}"))


def device_name(p):
    if p.get("external"):
        return None
    token = uuid.UUID(activation_id(p)).hex[:10]
    prefixes = {"wire_guard": "nwg", "open_vpn": "tun", "ikev2": "nxi"}
    if p["kind"] in prefixes:
        return prefixes[p["kind"]] + token
    if service(p) == "openconnect":
        return "noc" + token
    return None


def choose_device(p):
    if p["kind"] == "sstp":
        # Keep explicit units out of the way of automatically allocated ppp0, ppp1, ...
        return "ppp" + str(256 + uuid.UUID(activation_id(p)).int % 30000)
    if p["kind"] == "l2tp":
        # Some plugin versions accept "unit" but still allocate the first free
        # number. Verify the actual link against the saved rule after sign-in.
        used = {name for _, name in socket.if_nameindex()}
        return next((f"ppp{i}" for i in range(65536) if f"ppp{i}" not in used), None)
    return device_name(p)


def portal(p):
    gateway = p["gateway"]
    if ":" in gateway and gateway.count(":") > 1 and not gateway.startswith("["):
        gateway = "[" + gateway + "]"
    proto = PRESETS.get(p["kind"], p["protocol"])
    if p["identity"] and (p["auth"] == "provider" or proto == "fortinet"):
        gateway += "/" + quote(p["identity"], safe="")
    return gateway


def wireguard(p, secrets):
    values = original(p) or {}
    key = values.get("private") or secrets.get("primary","").strip()
    require(valid_key(key),"Enter a WireGuard private key from the VPN administrator.")
    wg = NM.SettingWireGuard.new()
    wg.props.private_key = key
    wg.props.peer_routes = False
    wg.props.ip4_auto_default_route = NM.Ternary.FALSE
    wg.props.ip6_auto_default_route = NM.Ternary.FALSE
    wg.props.listen_port = values.get("port",0)
    wg.props.mtu = values.get("mtu",0)
    peer = NM.WireGuardPeer.new()
    require(peer.set_public_key(p["identity"],False),"Invalid WireGuard public key.")
    require(peer.set_endpoint(p["gateway"],False),"Invalid WireGuard endpoint.")
    if values.get("psk"):
        peer.set_preshared_key(values["psk"],False)
        peer.set_preshared_key_flags(NM.SettingSecretFlags.NONE)
    peer.set_persistent_keepalive(values.get("keepalive",0))
    for net in parts(p["networks"]):
        require(peer.append_allowed_ip(net,False),"Invalid WireGuard allowed network.")
    wg.append_peer(peer)
    return wg


def openvpn(p, directory):
    host,_,port = p["gateway"].rpartition(":")
    if not host or not port.isdigit() or (host.count(":") and not host.endswith("]")):
        host,port=p["gateway"],"1194"
    data={"remote":host.strip("[]"), "port":port, "dev-type":"tun", "dev":device_name(p),
          "remote-cert-tls":"server", "proto-tcp":"yes" if p["protocol"]=="tcp" else "no",
          "connection-type":"password", "username":p["username"]}
    if not p["imported"]:
        require(Path(p["ca"]).is_file(),"Select an existing CA certificate.")
        data["ca"]=str(Path(p["ca"]).resolve())
        return data
    files,inline,values=original(p)
    base = Path(p["imported"]["path"]).parent
    data.update(values)
    for key,value in files.items():
        path=(base/value).resolve(strict=True)
        require(path.is_file() and path.is_relative_to(base) and path.stat().st_size<2_000_000,
                "Place referenced certificate and key files alongside the .ovpn file.")
        data["ta" if key=="tls-auth" else key]=str(path)
    for key,value in inline.items():
        target=directory/key
        fd=os.open(target,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
        with os.fdopen(fd,"w") as out:
            out.write(value)
        data["ta" if key=="tls-auth" else key]=str(target)
    if "cert" in data:
        data["connection-type"]="password-tls" if p["imported"]["password"] else "tls"
    return data


def sstp_ca(path, directory):
    # The SSTP plugin passes the CA filename to pppd's PTY command. Hand
    # it a fixed, simple path, even when the original filename has spaces.
    target = directory.resolve(strict=True) / "sstp-ca.pem"
    require(re.fullmatch(r"/[a-zA-Z0-9_./-]+", str(target)), "Choose a standard VPN runtime directory.")
    original, _ = read_config(Path(path))
    require("-----BEGIN CERTIFICATE-----" in original and "PRIVATE KEY" not in original,
            "Select the SSTP server's CA certificate in PEM format.")
    fd = os.open(target, os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "w") as stream:
        stream.write(original)
    return str(target)


def vpn_settings(p,secrets,directory,device):
    provider=service(p)
    vpn = NM.SettingVpn.new()
    vpn.props.service_type="org.freedesktop.NetworkManager."+provider
    gateway,user,identity=p["gateway"],p["username"],p["identity"]
    if provider=="openvpn":
        data=openvpn(p,directory)
        if p["imported"] and p["imported"]["key_password"]:
            vpn.add_secret("cert-pass",secrets.get("secondary",""))
    elif provider=="l2tp":
        data={"gateway":gateway,"user":user,"ipsec-enabled":"yes","machine-auth-type":"psk",
              "user-auth-type":"password","ipsec-psk-flags":"0","password-flags":"0"}
        if identity:
            data["domain"]=identity
        require(secrets.get("secondary"),"Enter the separate IPsec pre-shared key.")
        vpn.add_secret("ipsec-psk",secrets["secondary"])
    elif provider=="strongswan":
        data={"address":gateway,"user":user,"method":"eap","virtual":"yes","encap":"yes",
              "remote-identity":identity or gateway,
              "remote-ts":";".join(str(ipaddress.ip_network(n, strict=False)) for n in parts(p["networks"]))}
        if p["ca"]:
            data["certificate"]=p["ca"]
    elif provider=="sstp":
        data={"gateway":gateway,"user":user,"connection-type":"password","refuse-eap":"yes",
              "tls-ext":"yes"}
        if identity:
            data["domain"]=identity
        if p["ca"]:
            data["ca-cert"]=sstp_ca(p["ca"], directory)
    else:
        proto=PRESETS.get(p["kind"],p["protocol"])
        data={"gateway":portal(p),"protocol":proto,"cookie-flags":"2","gwcert-flags":"2",
              "gateway-flags":"2","prevent_invalid_cert":"yes"}
        if p["ca"]:
            data["cacert"]=p["ca"]
        if user:
            vpn.props.user_name=user
    if provider in ("l2tp", "sstp"):
        data["unit"] = device[3:]
    for key,value in data.items():
        if value:
            vpn.add_data_item(key,value)
    if provider!="openconnect" and secrets.get("primary"):
        vpn.add_secret("password",secrets["primary"])
    return vpn


def route_table(p):
    return 100000 + uuid.UUID(activation_id(p)).int % 2000000000


def scoped_networks(p, version):
    for value in parts(p["networks"]):
        net = ipaddress.ip_network(value, strict=False)
        if net.version == version:
            # Split /0 so never-default remains in force in both families.
            yield from (net.subnets() if net.prefixlen == 0 else [net])


def configure_ip(p,version,device):
    family=socket.AF_INET if version==4 else socket.AF_INET6
    ip=NM.SettingIP4Config.new() if version==4 else NM.SettingIP6Config.new()
    # Keep both connected routes and explicit permitted networks off the main
    # table. Only sockets with a matching output device can select this table.
    table=route_table(p)
    ip.props.route_table=table
    ip.props.never_default=True
    ip.props.ignore_auto_routes=True
    ip.props.ignore_auto_dns=True
    ip.props.method="auto"
    if p["kind"]=="wire_guard":
        for value in parts(p["address"]):
            addr=ipaddress.ip_interface(value)
            if addr.version==version:
                ip.add_address(NM.IPAddress.new(family,str(addr.ip),addr.network.prefixlen))
        ip.props.method="manual" if ip.get_num_addresses() else "disabled"
    if ip.props.method!="disabled":
        rule=NM.IPRoutingRule.new(family)
        rule.set_priority(12000+table%10000)
        rule.set_table(table)
        rule.set_oifname(device)
        ip.add_routing_rule(rule)
        for piece in scoped_networks(p, version):
            ip.add_route(NM.IPRoute.new(family,str(piece.network_address),piece.prefixlen,None,50))
    return ip


def build(p,secrets,directory):
    require(not p.get("external"), "A linked VPN is managed in the system network settings.")
    device = choose_device(p)
    require(device, "This VPN needs a verified network interface.")
    con=NM.SimpleConnection.new()
    setting=NM.SettingConnection.new()
    setting.props.id="Optinel · "+p["name"]
    setting.props.uuid=activation_id(p)
    setting.props.autoconnect=False
    setting.props.type="wireguard" if p["kind"]=="wire_guard" else "vpn"
    setting.add_permission("user",pwd.getpwuid(os.getuid()).pw_name,None)
    if p["kind"] not in ("sstp", "l2tp"):
        setting.props.interface_name=device
    if setting.props.type=="wireguard":
        vpn=wireguard(p,secrets)
    else:
        vpn=vpn_settings(p,secrets,directory,device)
    for item in [setting,vpn,configure_ip(p,4,device),configure_ip(p,6,device)]:
        con.add_setting(item)
    con.verify()
    return con
