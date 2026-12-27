"""Private Linux namespace only. Pair synthetic daemon reports with real TUN/TAP links."""
import os
from pathlib import Path
import subprocess
from unittest.mock import Mock, patch

if not (Path("/run/fixture-isolated").is_file() and os.getppid() == 1
        and Path("/provider/test_provider.py").is_file()):
    raise SystemExit("Run through test-vpn-networkmanager.sh")

__file__ = "/provider/test_provider.py"
__name__ = "managed_fixture"
exec(Path(__file__).read_text())


def ip(*args):
    subprocess.run(["/usr/sbin/ip", *args], check=True)


def setup_link(name, mode, local):
    ip("tuntap", "add", "dev", name, "mode", mode)
    ip("address", "add", local, "dev", name)
    ip("link", "set", name, "up")


setup_link("tailscale0", "tun", "100.84.0.1/32")
setup_link("zt0123", "tap", "10.24.9.1/16")
mac = ip_json("address", "show", "zt0123")[0]["address"]
tailnet = dict(sample("tailscale"), gateway="lab.ts.net")
zt = dict(sample("zero_tier"), gateway="8056c2e21c000001", identity="1234abc456")
reports = {
    "status": {"BackendState": "Running", "CurrentTailnet": {"MagicDNSSuffix": "lab.ts.net"},
               "Self": {"Online": True, "TailscaleIPs": ["100.84.0.1"], "ID": "node-a"}},
    "info": {"address": zt["identity"], "online": True},
    "listnetworks": [{"nwid": zt["gateway"], "portDeviceName": "zt0123", "mac": mac,
                      "status": "OK", "assignedAddresses": ["10.24.9.1/16"]}],
}

# Exercise discovery even if the system NetworkManager service is unavailable.
with patch.dict(globals(), network_info=Mock(
        side_effect=lambda _, action: reports[action])):
    rows = status(None, [tailnet, zt])["rows"]
    for p, name in ((tailnet, "tailscale0"), (zt, "zt0123")):
        record = rows[p["id"]]
        assert record["state"] == "up" and record["interface"] == name, record
    ip("link", "set", "tailscale0", "down")
    rows = status(None, [tailnet, zt])["rows"]
    assert rows[tailnet["id"]]["state"] == "unavailable"
    assert rows[zt["id"]]["state"] == "up"
    reports["listnetworks"][0]["status"] = "ACCESS_DENIED"
    assert status(None, [zt])["rows"][zt["id"]]["state"] == "unavailable"
ip("link", "del", "tailscale0")
ip("link", "del", "zt0123")
print("TUN/TAP validation, isolated network loss and membership revocation passed.")
