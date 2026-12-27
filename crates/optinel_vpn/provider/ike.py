"""Opt-in strongSwan support. Never edit an administrator's routing policy."""
IKE_POLICY = """charon-nm {
    install_routes = no
    plugins {
        kernel-netlink {
            install_routes_xfrmi = no
        }
    }
}
"""


def isolated_ike(root=Path("/etc"), owner=0):
    # Use a conservative, recognized configuration rather than guessing at
    # includes. An existing system-managed connection is still linkable.
    config = root / "strongswan.conf"
    folder = root / "strongswan.d"
    policy = folder / "zz-optinel.conf"
    try:
        for path in (config, folder, policy):
            info = path.lstat()
            if info.st_uid != owner or info.st_mode & 0o022 or stat.S_ISLNK(info.st_mode):
                return False
            if path != folder and (not stat.S_ISREG(info.st_mode) or info.st_size > 65536):
                return False
        if not folder.is_dir() or max(folder.glob("*.conf"), default=None) != policy:
            return False
        if policy.read_text().strip() != IKE_POLICY.strip():
            return False
        lines = [line.partition("#")[0].strip() for line in config.read_text().splitlines()]
        text = "\n".join(line for line in lines if line)
        return (text.splitlines()[-1:] == ["include strongswan.d/*.conf"]
                and text.count("{") == text.count("}"))
    except (OSError, UnicodeError):
        return False


def check_ike_routes(name, table):
    # A daemon with stale or overridden settings must not be admitted.
    for version in ("-4", "-6"):
        try:
            entries = ip_json(version, "route", "show", "table", "all")
        except (subprocess.SubprocessError, OSError, ValueError):
            raise ProfileError("Unable to check strongSwan routes. Reconnect the VPN.") from None
        for route in entries:
            if route.get("dev") != name or route.get("type", "unicast") != "unicast":
                continue
            # Linux creates this per-interface link-local prefix automatically.
            if (version == "-6" and route.get("dst") == "fe80::/64"
                    and route.get("protocol") == "kernel" and route.get("table") == "main"):
                continue
            require(str(route.get("table")) == table,
                    "strongSwan installed additional routes. Check the isolation configuration.")
