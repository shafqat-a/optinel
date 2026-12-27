"""Check that the desktop helper can only reach the private relay."""
from pathlib import Path
import socket
import subprocess
import tempfile

source = Path(__file__).resolve().parents[1] / "crates/remote_desktop/src/backends/rdp/vpn_relay.py"
probe = """
import socket
assert [name for _, name in socket.if_nameindex()] == ['lo']
for family, addr in [(socket.AF_INET, '192.0.2.1'), (socket.AF_INET6, '2001:db8::1')]:
    for kind in (socket.SOCK_DGRAM, socket.SOCK_STREAM):
        with socket.socket(family,kind) as s:
            s.settimeout(1)
            assert s.connect_ex((addr,3389)) != 0
with socket.create_connection(('127.0.0.1',44115),timeout=2) as s:
    s.sendall(b'rdp')
    assert s.recv(64) == b'bound'
"""
with tempfile.TemporaryDirectory() as tmp, socket.socket(socket.AF_UNIX) as listener:
    listener.bind(f"{tmp}/relay")
    listener.listen()
    listener.settimeout(3)
    with subprocess.Popen([
        "/usr/bin/bwrap", "--die-with-parent", "--unshare-net", "--unshare-pid",
        "--ro-bind", "/", "/", "--tmpfs", "/tmp", "--tmpfs", "/run", "--proc", "/proc",
        "--dev", "/dev", "--ro-bind", tmp, "/run/optinel",
        "/usr/bin/python3","-I","-c",source.read_text(), "44115",
        "/usr/bin/python3","-I","-c",probe,
    ],cwd="/") as child:
        peer, _ = listener.accept()
        with peer:
            assert peer.recv(64)==b"rdp"
            peer.sendall(b"bound")
        assert child.wait(4)==0
print("RDP relay accepted TCP and blocked direct IPv4, IPv6 and UDP.")
