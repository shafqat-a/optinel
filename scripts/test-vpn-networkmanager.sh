#!/bin/bash
set -euo pipefail
cd "$(dirname "$(realpath "$0")")/.."
if (( EUID!=0 )); then
    exec sudo -n unshare -mniu --pid --fork --mount-proc --kill-child \
        bash "$PWD/scripts/test-vpn-networkmanager.sh" "$(readlink /proc/self/ns/net)"
fi
[[ $$ = 1 && $# = 1 && $(readlink /proc/self/ns/net) != "$1" ]]
mount --make-rprivate /
mount -t sysfs sysfs /sys
mount -t tmpfs tmpfs /run
R=/run/fixture
mkdir -p "$R"/{root,usr,etc,sys,proc,dev,run,var,tmp,provider}
chmod 1777 "$R/tmp"
for d in usr etc sys;do
    mount --bind "/$d" "$R/$d"
    mount -o remount,bind,ro "$R/$d"
done
for d in NetworkManager netplan; do
    if [[ -d "$R/etc/$d" ]]; then mount -t tmpfs tmpfs "$R/etc/$d"; fi
done
for d in bin sbin lib lib64;do ln -s "usr/$d" "$R/$d";done
for d in null zero random urandom;do
    touch "$R/dev/$d"
    mount --bind "/dev/$d" "$R/dev/$d"
done
mount -t proc proc "$R/proc"
cp -r crates/optinel_vpn/provider/. "$R/provider/"
cp scripts/vpn-linked-fixture.py "$R/linked.py"
touch "$R/run/test-linked-profiles"
if [[ -x /usr/libexec/nm-openvpn-service && -c /dev/net/tun ]]; then
    mkdir -p "$R/dev/net"
    touch "$R/dev/net/tun" "$R/run/fixture-isolated"
    mount --bind /dev/net/tun "$R/dev/net/tun"
    cp scripts/vpn-openvpn-fixture.sh "$R/fixture.sh"
    cp scripts/vpn-managed-fixture.py "$R/managed.py"
fi
cat >"$R/test.sh" <<'ISOLATED'
set -eu
mkdir -p /run/dbus /root /var/lib/NetworkManager /run/user/0
ip link set lo up
ip link add base type dummy
ip addr add 192.0.2.5/24 dev base
ip link set base up
ip route add default via 192.0.2.1
dbus-daemon --system --fork --nopidfile
cat >/tmp/NetworkManager.conf <<'EOF'
[main]
plugins=keyfile
auth-polkit=false
dns=none
rc-manager=unmanaged
no-auto-default=*
configure-and-quit=no
[connectivity]
enabled=false
[keyfile]
path=/run/nm-connections
unmanaged-devices=interface-name:base
EOF
NetworkManager --no-daemon --config=/tmp/NetworkManager.conf --log-level=WARN >/tmp/nm.log 2>&1 &
trap 'tail -8 /tmp/nm.log' EXIT
python3 -I - <<'PY'
import time, subprocess
for _ in range(100):
    p = subprocess.run(['nmcli','-t','general'],capture_output=True)
    if p.returncode==0:
        print(p.stdout)
        break
    time.sleep(.03)
else:
    print(p.stderr)
    raise SystemExit(1)
PY
ip -j link show | python3 -c 'import json,sys;print([i["ifname"] for i in json.load(sys.stdin)])'
cd /provider
python3 -I - <<'PY'
from pathlib import Path
__file__="/provider/test_provider.py"
__name__="isolate"
exec(Path(__file__).read_text())
client=NM.Client.new(None)
profiles = []
baseline=ip_json("route","show","default")
for n in range(1,4):
    p=sample("wire_guard")
    p.update(identity=PUBLIC,address=f"10.24.{n}.5/32, fd01:{n}::5/128",
             gateway="192.0.2.2:51820",networks="0.0.0.0/0, ::/0")
    start(client,p,{"primary":TEST_KEY})
    profiles.append(p)
fresh = NM.Client.new(None)
assert ip_json("route","show","default")==baseline
rows=status(fresh,profiles)["rows"]
assert len(rows)==3
for p in profiles:
    dev=device_name(p)
    assert rows[p["id"]]["interface"]==dev
    for family, addr in [("-4","10.24.0.8"),("-6","fd01::1")]:
        route=ip_json(family,"route","get",addr,"oif",dev)[0]
        assert route["dev"]==dev and int(route["table"])>1000
    assert fresh.get_connection_by_uuid(activation_id(p)).get_unsaved()
    stop(fresh,p)
print("Three concurrent volatile profiles, two IP families and an unchanged default route.")
PY
if nmcli -t -f TYPE connection show | rg -q 'wireguard'; then exit 1; fi
python3 -I /linked.py
if [[ -f /managed.py ]]; then python3 -I /managed.py; fi
if [[ -f /fixture.sh ]]; then source /fixture.sh; fi
ISOLATED
exec env -i PATH=/usr/bin:/usr/sbin HOME=/root LANG=C.UTF-8 chroot "$R" /bin/bash /test.sh
