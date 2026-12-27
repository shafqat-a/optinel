"""Strict, data-only imports for the embedded Linux NetworkManager adapter."""
import base64
import configparser
import hashlib
import hmac
import ipaddress
import json
import os
from pathlib import Path
import re
import shlex
import stat
import uuid


class ProfileError(Exception):
    """Only fixed, credential-free messages may be returned to the application."""


def require(valid, message):
    if not valid:
        raise ProfileError(message)


def parts(value):
    return [s for s in re.split(r"[\s,;]+", value) if s]


def read_config(path):
    require(path.is_file() and path.stat().st_size <= 2_000_000, "Select a local profile smaller than 2 MB.")
    with path.open("rb") as stream:
        data = stream.read(2_000_001)
    require(len(data) <= 2_000_000 and b"\0" not in data, "Invalid configuration file.")
    return data.decode("utf-8-sig"), hashlib.sha256(data).hexdigest()


def valid_key(key):
    try:
        raw = base64.b64decode(key, validate=True)
        return len(raw) == 32 and any(raw)
    except ValueError:
        return False


def parse_wireguard(text):
    config = configparser.ConfigParser(interpolation=None, inline_comment_prefixes=("#",))
    config.read_string(text)
    require(set(config.sections()) == {"Interface","Peer"} and not config.defaults(),
            "Select a WireGuard configuration with one interface and one peer.")
    local, peer = config["Interface"], config["Peer"]
    require(set(local) <= {"address","dns","privatekey","listenport","mtu"} and
            set(peer) <= {"endpoint","publickey","allowedips","presharedkey","persistentkeepalive"},
            "Remove shell hooks, routing tables and unsupported WireGuard options before importing.")
    require(valid_key(local.get("privatekey","")) and valid_key(peer.get("publickey","")),
            "Check the WireGuard private key and peer public key.")
    if "presharedkey" in peer:
        require(valid_key(peer["presharedkey"]), "Check the WireGuard pre-shared key.")
    addresses = [str(ipaddress.ip_interface(x)) for x in parts(local["address"])]
    nets = [str(ipaddress.ip_network(x,strict=False)) for x in parts(peer["allowedips"])]
    dns = [str(ipaddress.ip_address(x)) for x in parts(local.get("dns",""))]
    require(addresses and nets and peer.get("endpoint"), "An address, peer, endpoint and allowed networks are required.")
    info = {"kind":"wire_guard", "address":", ".join(addresses), "identity":peer["publickey"],
            "gateway":peer["endpoint"], "networks":", ".join(nets), "dns":", ".join(dns),
            "protocol":"udp"}
    keys = {"private":local["privatekey"], "psk":peer.get("presharedkey"),
            "keepalive":int(peer.get("persistentkeepalive","0")),
            "mtu":int(local.get("mtu","0")), "port":int(local.get("listenport","0"))}
    summary = "One peer · private key in file" + (" · pre-shared key" if keys["psk"] else "")
    return info, keys, summary, False, False


MATERIAL = {"ca","cert","key","tls-auth","tls-crypt","tls-crypt-v2"}
OPTIONS = {"client","dev","dev-type","remote","proto","port","persist-key","persist-tun","nobind",
           "resolv-retry","remote-cert-tls","tls-client","auth-user-pass","auth-nocache","route",
           "route-ipv6","dhcp-option","verb","cipher","auth","data-ciphers","data-ciphers-fallback",
           "key-direction","tls-version-min","verify-x509-name","tun-mtu","mssfix","route-nopull",
           "pull","explicit-exit-notify","keepalive","ping","ping-restart","reneg-sec","float",
           "connect-timeout","remote-random","fast-io","mute-replay-warnings","mute","sndbuf","rcvbuf"}


def ovpn_directives(text):
    lines = iter(text.splitlines())
    options, embedded = {}, {}
    for raw in lines:
        line = raw.strip()
        if not line or line.startswith(("#",";")):
            continue
        if line.startswith("<"):
            name = line[1:-1]
            require(name in MATERIAL and line.endswith(">") and name not in embedded and name not in options,
                    "Unsupported or duplicate inline section. Use Keychain for username and password.")
            values=[]
            for item in lines:
                if item.strip() == f"</{name}>":
                    break
                values.append(item)
            else:
                raise ProfileError("An inline certificate or key section is incomplete.")
            embedded[name] = "\n".join(values) + "\n"
            continue
        fields = shlex.split(line,comments=True)
        name, args = fields[0],fields[1:]
        require(name in OPTIONS | MATERIAL, "Unsupported OpenVPN directive. Scripts, plugins and default route changes are blocked.")
        require(name not in embedded and (name not in options or name in ("route","route-ipv6","dhcp-option")),
                "Use a profile with one server and no duplicate settings.")
        options.setdefault(name,[]).append(args)
    return options, embedded


def parse_openvpn(text):
    opts, inline = ovpn_directives(text)
    def arg(key,default=""):
        values = opts.get(key,[[]])[0]
        return values[0] if values else default

    require(arg("dev","tun").startswith("tun") and arg("dev-type","tun")=="tun",
            "Only routed OpenVPN tunnels are supported.")
    require(arg("remote-cert-tls","server")=="server", "The VPN peer must use a server certificate.")
    require(not arg("auth-user-pass"), "Remove the password file and use Keychain or Ask when connecting.")
    remote = opts.get("remote",[[]])[0]
    require(0<len(remote)<=3,"Select an OpenVPN profile with one remote server.")
    host = remote[0]
    if ":" in host and not host.startswith("["):
        host=f"[{host}]"
    port = int(remote[1] if len(remote)>1 else arg("port","1194"))
    transport = remote[2] if len(remote)>2 else arg("proto","udp")
    require(transport in {"tcp","tcp-client","tcp4-client","tcp6-client","udp","udp4","udp6"},
            "Select an OpenVPN TCP client or UDP profile.")
    networks,dns = [],[]
    for route in opts.get("route",[]):
        network=ipaddress.ip_network(route[0]+("/"+route[1] if len(route)>1 else ""),strict=False)
        require(network.prefixlen!=0,"Review the allowed networks manually. Default routes are blocked.")
        networks.append(str(network))
    for route in opts.get("route-ipv6",[]):
        network=ipaddress.ip_network(route[0],strict=False)
        require(network.prefixlen!=0,"Default routes are blocked.")
        networks.append(str(network))
    for option in opts.get("dhcp-option",[]):
        if option[0] in ("DNS","DNS6"):
            dns.append(str(ipaddress.ip_address(option[1])))
    material = MATERIAL.intersection(set(inline)|set(opts))
    require("ca" in material,"An OpenVPN CA certificate is required.")
    password = "auth-user-pass" in opts
    require(("key" in material)==("cert" in material) and ("cert" in material or password),
            "Provide a client certificate and key or enable username and password authentication.")
    info={"kind":"open_vpn","gateway":f"{host}:{port}",
          "protocol":"tcp" if transport.startswith("tcp") else "udp",
          "networks":", ".join(networks), "dns":", ".join(dns)}
    values={}
    for key in ("auth","cipher","data-ciphers","data-ciphers-fallback","tls-version-min","tun-mtu"):
        if key in opts:
            value=arg(key)
            require(re.fullmatch(r"[a-zA-Z0-9_:.-]{1,180}",value) and value.lower()!="none",
                    "Invalid OpenVPN security or transport setting.")
            values[key]=value
    if "verify-x509-name" in opts:
        check = opts["verify-x509-name"][0]
        mode = check[1] if len(check)==2 else "subject"
        require(mode in ("name","name-prefix","subject"),"Invalid server certificate identity check.")
        values["verify-x509-name"]=mode+":"+check[0]
    if "tls-auth" in material:
        setting=opts.get("tls-auth",[[]])[0]
        direction=arg("key-direction",setting[1] if len(setting)>1 else "")
        if direction:
            require(direction in ("0","1"),"Invalid TLS key direction.")
            values["ta-dir"]=direction
    files={key:arg(key) for key in material if key not in inline}
    key_password="ENCRYPTED" in inline.get("key","") or "key" in files
    summary="CA verified on connect · "+("client certificate" if "cert" in material else "password")
    if "cert" in material and password:
        summary+=" + password"
    if material.intersection({"tls-auth","tls-crypt","tls-crypt-v2"}):
        summary+=" · TLS key"
    return info, (files,inline,values), summary,password,key_password


def inspect_file(filename):
    path = Path(filename).resolve(strict=True)
    require(path.suffix.lower() in (".conf",".ovpn"),"Choose a .conf or .ovpn file.")
    text,digest=read_config(path)
    parse = parse_wireguard if path.suffix.lower()==".conf" else parse_openvpn
    info,_,summary,password,key_password = parse(text)
    info["imported"]={"path":str(path),"digest":digest,"summary":summary,"password":password,"key_password":key_password}
    return info


def original(profile):
    imported=profile.get("imported")
    if not imported:
        return None
    text,digest=read_config(Path(imported["path"]))
    require(hmac.compare_digest(digest,imported["digest"]), "The VPN file changed. Review and import it again.")
    if profile["kind"]=="wire_guard":
        return parse_wireguard(text)[1]
    return parse_openvpn(text)[1]
