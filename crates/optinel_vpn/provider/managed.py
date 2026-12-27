"""Read-only discovery. Never join, leave, change DNS, or reconfigure a managed network."""
from functools import lru_cache


MANAGED = ("tailscale", "zero_tier")


@lru_cache(maxsize=3)
def network_info(kind, action):
    cli = "tailscale" if kind == "tailscale" else "zerotier-cli"
    args = ["status", "--json"] if kind == "tailscale" else ["-j", action]
    paths = [f"{directory}/{cli}" for directory in ("/usr/bin", "/usr/sbin", "/usr/local/bin")]
    binary = next((path for path in paths if os.access(path, os.X_OK)), None)
    require(binary, f"Install {cli} and sign in to the network before using this route.")
    try:
        proc = subprocess.run([binary, *args], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                              stderr=subprocess.DEVNULL, timeout=2, check=False)
        if not proc.returncode:
            return json.loads(proc.stdout)
    except (OSError, subprocess.SubprocessError, ValueError):
        pass
    raise ProfileError(f"Cannot read {cli} status. Check the service and your access to it.")


def managed_device(links, addresses, mode):
    assigned = {ipaddress.ip_interface(addr).ip for addr in addresses}
    matches = []
    for link in links:
        info = link.get("linkinfo", {})
        if "UP" not in link.get("flags", []) or info.get("info_kind") != "tun":
            continue
        if info.get("info_data", {}).get("type") != mode:
            continue
        if any(ipaddress.ip_address(a["local"]) in assigned for a in link.get("addr_info", [])):
            matches.append(link)
    require(len(matches) == 1,
            "No unique active interface matches this network. Check the client’s IP assignment.")
    return matches[0]


def network_name(value):
    return value.strip().rstrip(".").lower()


def observe_tailnet(p, links):
    state = network_info("tailscale", "status")
    node = state.get("Self") or {}
    require(state.get("BackendState") == "Running" and node.get("Online") is True and node.get("ID"),
            "Sign in and connect in Tailscale, then retry.")
    tailnet = state.get("CurrentTailnet") or {}
    names = {network_name(tailnet.get(k) or "") for k in ("Name", "MagicDNSSuffix")}
    name = network_name(p["gateway"])
    require(name and name in names, "Switch Tailscale to the saved tailnet before connecting.")
    hosts = {network_name(node.get(k) or "") for k in ("HostName", "DNSName")}
    require(not p["identity"] or network_name(p["identity"]) in hosts,
            "The Tailscale device does not match the saved device.")
    addresses = node.get("TailscaleIPs") or state.get("TailscaleIPs") or []
    device = managed_device(links, addresses, "tun")
    return device, ["tailscale", name, node["ID"], sorted(addresses)]


def observe_zerotier(p, links):
    node = network_info("zero_tier", "info")
    require(node.get("online") is True and node.get("address"),
            "Connect the ZeroTier client and retry.")
    require(not p["identity"] or p["identity"].lower() == node["address"].lower(),
            "The ZeroTier node does not match the saved node ID.")
    wanted = p["gateway"].lower()
    networks = network_info("zero_tier", "listnetworks")
    candidates = [n for n in networks if (n.get("id") or n.get("nwid", "")).lower() == wanted]
    require(len(candidates) == 1 and candidates[0].get("status") == "OK",
            "Join the saved ZeroTier network and wait for membership approval.")
    net = candidates[0]
    addresses = net.get("assignedAddresses", [])
    candidates = [link for link in links if link["ifname"] == net.get("portDeviceName")
                  and net.get("mac") and link.get("address", "").lower() == net["mac"].lower()]
    device = managed_device(candidates, addresses, "tap")
    return device, ["zerotier", wanted, node["address"], net["mac"], sorted(addresses)]


def managed_status(p, links):
    try:
        observe = observe_tailnet if p["kind"] == "tailscale" else observe_zerotier
        device, identity = observe(p, links)
        token = hashlib.sha256(json.dumps(identity).encode()).hexdigest()
        return {"state":"up", "activation":token, "interface":device["ifname"],
                "index":device["ifindex"], "dns":parts(p["dns"])}
    except ProfileError as exc:
        reason = str(exc)
    except (AttributeError, KeyError, ValueError, TypeError, IndexError):
        reason = "The managed network client returned incomplete network details."
    return {"state":"unavailable", "reason":reason}
