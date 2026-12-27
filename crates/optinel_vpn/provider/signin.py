"""Use OpenConnect's authentication-only mode before creating a volatile NM tunnel."""
import re
from urllib.parse import urlsplit


def openconnect_results(output):
    # OpenConnect emits shell assignments. Treat them as opaque data. Never
    # execute them, and never forward user-controlled switches to the NM plugin.
    invalid = "OpenConnect returned invalid sign-in details. Try the desktop sign-in agent."
    require(len(output) <= 131072, invalid)
    values = {}
    try:
        for line in output.decode("utf-8").splitlines():
            field = re.fullmatch(r"(COOKIE|HOST|CONNECT_URL|FINGERPRINT|RESOLVE)=(?:'([^'\x00-\x1f]*)')?", line)
            require(field and field[1] not in values, invalid)
            values[field[1]] = field[2] or ""
        url = urlsplit(values["CONNECT_URL"])
        require(url.scheme == "https" and url.hostname and url.username is None and
                not url.query and not url.fragment and url.port != 0, invalid)
        require(all(not s.isspace() for s in values["CONNECT_URL"]), invalid)
        require(values["COOKIE"] and values["CONNECT_URL"].startswith("https://"), invalid)
        pin = values["FINGERPRINT"]
        require(pin.startswith("pin-sha256:") and valid_key(pin[11:]), invalid)
        result = {"cookie": values["COOKIE"], "gwcert": pin, "gateway": values["CONNECT_URL"]}
        if values.get("RESOLVE"):
            name, sep, target = values["RESOLVE"].partition(":")
            require(sep and name.lower() == url.hostname and not name.startswith("-"), invalid)
            ipaddress.ip_address(target)
            result["resolve"] = values["RESOLVE"]
        return result
    except (KeyError, ValueError, UnicodeError):
        raise ProfileError(invalid) from None


def sign_in(p, vpn, secrets):
    binary = next((path for path in ("/usr/sbin/openconnect", "/usr/bin/openconnect")
                   if os.access(path, os.X_OK)), "/usr/sbin/openconnect")
    password = secrets.get("primary", "")
    require(password and not any(s in password for s in "\r\n\x00") and p["username"],
            "Enter your VPN username and password.")
    proto = vpn.get_data_item("protocol")
    cmd = [binary, "--authenticate", "--non-inter", "--passwd-on-stdin",
           "--protocol=" + proto, "--user=" + p["username"]]
    if p["ca"]:
        require(Path(p["ca"]).is_file(), "Choose an existing VPN CA certificate.")
        cmd.append("--cafile=" + str(Path(p["ca"]).resolve()))
    # Fortinet selects the realm using an initial URL path. Other clients
    # present the choice in their authentication form.
    if proto != "fortinet" and p["identity"]:
        cmd.append("--authgroup=" + p["identity"])
    cmd.append(portal(p))
    try:
        proc = subprocess.run(cmd, input=(password + "\n").encode(), timeout=60,
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                              env={"LC_ALL": "C", "PATH": "/usr/sbin:/usr/bin"})
    except subprocess.TimeoutExpired:
        raise ProfileError("OpenConnect sign-in timed out. Check the VPN gateway.") from None
    except OSError:
        raise ProfileError("Install the OpenConnect client to sign in with a password.") from None
    require(proc.returncode == 0,
            "OpenConnect sign-in failed. Check the gateway, CA and password. For MFA, choose Desktop sign-in.")
    for name, value in openconnect_results(proc.stdout).items():
        # The volatile connection owns the short-lived authentication result.
        # Do not give NetworkManager the password or request a second login.
        vpn.add_data_item(name + "-flags", "0")
        vpn.add_secret(name, value)
