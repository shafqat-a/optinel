"""Exercise the installed NM plugin against an ephemeral local server."""
import sys
import os
from pathlib import Path
import subprocess

if not (Path("/run/fixture-isolated").is_file() and os.getppid() == 1):
    raise SystemExit("Use scripts/test-vpn-gateways.sh")

__file__ = "/provider/test_provider.py"
__name__ = "isolate"
exec(Path(__file__).read_text())

kind = sys.argv[1]
presets = {"anyconnect": "any_connect", "gp": "global_protect", "f5": "open_connect"}
p = sample(presets.get(kind, kind))
p.update(username="labuser", gateway="198.51.100.1", dns="10.24.0.53", auth="ask")
if kind in ("anyconnect", "fortinet", "gp", "f5"):
    p.update(gateway="198.51.100.1:4443", ca="/tmp/ca.pem")
if kind == "sstp":
    p.update(gateway="gateway.lab", ca="/tmp/ca.pem")
if kind == "ikev2":
    p.update(identity="gateway.lab", ca="/tmp/ca.pem")

client = NM.Client.new(None)
baseline = ip_json("route", "show", "default")
destination = "10.24.9.42"
secrets = dict(primary=Path("/tmp/acct").read_text().strip(),
               secondary=Path("/tmp/machine").read_text().strip())


def ordinary_route():
    assert ip_json("route", "show", "default") == baseline
    assert ip_json("route", "get", destination)[0]["dev"] == "uplink"


def verify_sign_in():
    if kind == "fortinet":
        p.update(identity="LabRealm")
    if kind == "gp":
        p.update(identity="Default gateway")
    if kind == "f5":
        p.update(protocol="f5")
    vpn = build(p, secrets, Path("/tmp")).get_setting_vpn()
    sign_in(p, vpn, secrets)
    assert all(vpn.get_secret(k) for k in ("cookie", "gateway", "gwcert"))
    assert not vpn.get_secret("password")
    assert not vpn.get_data_item("cookie")
    verify_gateway_refusal()
    if kind == "fortinet":
        assert b"GET /LabRealm" in Path("/tmp/server.log").read_bytes()
        verify_second_factor()
    ordinary_route()
    print(kind, "sign-in passed. The test server does not provide a tunnel.")


def verify_gateway_refusal():
    # The OpenConnect fixtures deliberately reject the final tunnel request.
    # Require the installed NM plugin to reach the expected protocol endpoint.
    endpoints = {
        "fortinet": (b"GET /remote/sslvpn-tunnel", b"403"),
        "gp": (b"GET /ssl-tunnel-connect.sslvpn", b"502"),
        "f5": (b"GET /myvpn", b"504"),
    }
    path, code = endpoints[kind]
    try:
        start(client, p, secrets)
    except ProfileError:
        pass
    else:
        raise AssertionError("NetworkManager accepted a refused VPN")
    lines = Path("/tmp/server.log").read_bytes().splitlines()
    # Do not include the request or its authentication parameters in a failure.
    reached = any(path in line and (b'" ' + code + b' ') in line for line in lines)
    assert reached, "The NM plugin did not reach the expected tunnel refusal"
    fresh = NM.Client.new(None)
    assert not any(a.get_uuid() == activation_id(p) and a.get_state() == NM.ActiveConnectionState.ACTIVATED
                   for a in fresh.get_active_connections())
    ordinary_route()
    print(kind, "reached its tunnel endpoint and stopped on refusal.")


def verify_second_factor():
    import ssl
    from urllib.request import urlopen

    context = ssl.create_default_context(cafile=p["ca"])
    with urlopen("https://" + p["gateway"] + "/CONFIGURE", data=b"want_2fa=1",
                 timeout=3, context=context) as response:
        assert response.status == 201
    vpn = build(p, secrets, Path("/tmp")).get_setting_vpn()
    try:
        sign_in(p, vpn, secrets)
    except ProfileError as error:
        assert "Desktop sign-in" in str(error)
        assert not vpn.get_secret("cookie")
        print("Fortinet stopped at the second factor and offered desktop sign-in.")
    else:
        raise AssertionError("A password was accepted despite the extra challenge")


ordinary_route()
if kind in ("fortinet", "gp", "f5"):
    verify_sign_in()
    sys.exit(0)
if kind in ("sstp", "anyconnect"):
    wrong = dict(p, id=str(uuid.uuid4()), ca="/tmp/other.pem")
    try:
        start(client, wrong, secrets)
    except ProfileError:
        assert not any(c.get_uuid() == activation_id(wrong) and c.get_state() == NM.ActiveConnectionState.ACTIVATED
                       for c in NM.Client.new(None).get_active_connections())
        ordinary_route()
        print(kind, "rejected an unrelated CA", flush=True)
    else:
        raise AssertionError("Unexpected certificate approval")
    client = NM.Client.new(None)


def verify_tcp(dev):
    # The application runs without network administrator privileges. Require a
    # TCP round trip and check the peer actually saw the chosen tunnel address.
    subprocess.run(["setpriv", "--reuid=65534", "--regid=65534", "--clear-groups", "--no-new-privs",
                    "/usr/bin/python3", "-I", "-c", """
import socket, sys
with socket.socket() as s:
    s.settimeout(4)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_BINDTODEVICE, sys.argv[1].encode() + bytes([0]))
    s.connect((sys.argv[2], 3389))
    assert s.makefile("rb").read(64) == s.getsockname()[0].encode()
    print("Unprivileged TCP verified via", sys.argv[1], flush=True)
""", dev, destination], check=True)


def verify_saved_vpn():
    # Install a separate system connection with temporary credentials inside
    # this private root. Optinel must use the pre-existing record as-is.
    with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
        template = dict(p, id=str(uuid.uuid4()))
        conn = build(template, secrets, Path(tmp))
        conn.get_setting_connection().props.id = "Saved lab VPN"
        keyfile = Path("/run/nm-connections/linked.nmconnection")
        data = NM.keyfile_write(conn, NM.KeyfileHandlerFlags.NONE).to_data()[0]
        with keyfile.open("x") as f:
            keyfile.chmod(0o600)
            f.write(data)
        subprocess.run(["nmcli", "con", "load", str(keyfile)], check=True)
        linked = dict(sample(kind), auth="provider", username="", gateway="", external=conn.get_uuid())
        start(NM.Client.new(None), linked, {})
        owner = NM.Client.new(None)
        row = status(owner, [linked])["rows"][linked["id"]]
        assert row["state"] == "up", row
        verify_tcp(row["interface"])
        stop(owner, linked, expected=row["activation"])
        assert NM.Client.new(None).get_connection_by_uuid(conn.get_uuid()).get_id() == "Saved lab VPN"
        ordinary_route()
        print(kind, "saved system VPN passed traffic, disconnected and kept its NetworkManager profile.")


start(client, p, secrets)
fresh = NM.Client.new(None)
record = status(fresh, [p])["rows"][p["id"]]
assert record["state"] == "up" and record["dns"] == [p["dns"]], record
assert fresh.get_connection_by_uuid(activation_id(p)).get_unsaved()
ordinary_route()
dev = record["interface"]
route = ip_json("route", "get", destination, "oif", dev)[0]
assert route["dev"] == dev and str(route["table"]) == str(route_table(p)), route

verify_tcp(dev)
stop(fresh, p)
ordinary_route()
print(kind, "connected, passed traffic and disconnected. Ordinary routing unchanged.")
if kind in ("l2tp", "sstp", "ikev2"):
    verify_saved_vpn()
