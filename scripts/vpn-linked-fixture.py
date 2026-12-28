"""Check saved system profiles inside test-vpn-networkmanager.sh only."""
import os
from pathlib import Path

if os.getppid() != 1 or not Path("/run/test-linked-profiles").is_file():
    raise SystemExit("Use scripts/test-vpn-networkmanager.sh")

__file__ = "/provider/test_provider.py"
__name__ = "isolated"
exec(Path(__file__).read_text())
exec(Path("/provider/main.py").read_text())


def saved(number, interface=None):
    uid = str(uuid.uuid4())
    keyfile = Path(f"/run/nm-connections/work{number}.nmconnection")
    # Identical display names must not lead to activation of the wrong tunnel.
    keyfile.write_text(f"""[connection]
id=Work VPN
type=wireguard
interface-name=wgwork{interface or number}
uuid={uid}
autoconnect=false

[wireguard]
private-key={TEST_KEY}

[ipv4]
address1=10.27.{number}.1/24
method=manual
never-default=true

[ipv6]
method=disabled
""")
    keyfile.chmod(0o600)
    subprocess.run(["nmcli", "connection", "load", str(keyfile)], check=True)
    p = sample("wire_guard")
    p.update(name=f"Alias {number}", external=uid, auth="provider", networks=f"10.27.{number}.0/24",
             gateway="", username="", dns="")
    return p


def check_rows():
    return run(dict(action="status", profiles=[first, second]))["rows"]


def reject(request):
    try:
        run(request)
    except ProfileError:
        return
    raise AssertionError("An unsafe action succeeded")


def disconnect(profile, activation):
    return dict(action="stop", profile=profile, activation=activation)


def saved_ids():
    return sorted(c.get_uuid() for c in NM.Client.new(None).get_connections())


baseline = ip_json("route", "show", "default")
Path("/run/nm-connections").mkdir(exist_ok=True)
first, second = saved(1), saved(2)
conflict = saved(3, interface=2)
original = saved_ids()
assert set(original) >= {first["external"], second["external"]}
assert not check_rows()
reject(dict(action="start", profile=dict(first, kind="sstp")))
reject(dict(action="start", profile=dict(first, external=str(uuid.uuid4()))))
assert not check_rows()
run(dict(action="start", profile=second))
rows = check_rows()
assert set(rows) == {second["id"]} and rows[second["id"]]["interface"] == "wgwork2"
current = rows[second["id"]]["activation"]
reject(dict(action="start", profile=conflict))
assert check_rows()[second["id"]]["activation"] == current
run(dict(action="start", profile=second))
assert check_rows()[second["id"]]["activation"] == current
subprocess.run(["nmcli", "-w", "10", "con", "up", "uuid", first["external"]], check=True)
rows = check_rows()
assert len(rows) == 2 and rows[first["id"]]["interface"] == "wgwork1"
other = rows[first["id"]]["activation"]
reject(disconnect(dict(first, kind="sstp"), other))
reject(disconnect(second, other))
reject(dict(action="stop", profile=second))
assert check_rows() == rows
run(disconnect(second, current))
assert check_rows() == {first["id"]: rows[first["id"]]}
run(dict(action="start", profile=second))
new = check_rows()[second["id"]]["activation"]
assert new != current
reject(disconnect(second, current))
assert check_rows()[second["id"]]["activation"] == new
run(disconnect(second, new))
run(disconnect(first, other))
assert not check_rows()
assert saved_ids() == original and ip_json("route", "show", "default") == baseline
for linked in (first, second):
    conn = NM.Client.new(None).get_connection_by_uuid(linked["external"])
    assert conn.get_id() == "Work VPN" and not conn.get_setting_connection().get_autoconnect()
print("Two saved VPNs, exact activation, external start, reconnect and stale disconnect checks passed.")
