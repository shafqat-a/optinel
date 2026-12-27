#!/bin/bash
# Invoked only by the private NetworkManager test, inside its disposable chroot.
set -euo pipefail
[[ $$ = 1 && -f /provider/test_provider.py && -e /run/fixture-isolated ]]
umask 077
cd /tmp
ip netns add server
server_net() { nsenter --net=/run/netns/server -- "$@"; }
ip link add uplink type veth peer name wan
ip link set wan netns server
server_net ip link set lo up
server_net ip address add 198.51.100.1/24 dev wan
server_net ip link set wan up
nmcli connection add type ethernet ifname uplink con-name lab ipv4.method manual \
    ipv4.addresses 198.51.100.2/24 ipv4.gateway 198.51.100.1 ipv4.route-metric 755 ipv6.method disabled
nmcli --wait 15 connection up lab
openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -x509 -days 1 \
    -subj /CN=TestCA -keyout ca.key -out ca.pem 2>/dev/null
for role in server client; do
    openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj "/CN=$role" \
        -keyout "$role.key" -out "$role.csr" 2>/dev/null
    printf 'basicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=%sAuth\n' "$role" >role.conf
    openssl x509 -req -days 1 -in "$role.csr" -CA ca.pem -CAkey ca.key -CAcreateserial \
        -extfile role.conf -out "$role.pem" 2>/dev/null
done
server_net openvpn --daemon fixture --dev tun0 --proto udp4 --local 198.51.100.1 \
    --port 1194 --topology subnet --server 10.24.0.0 255.255.255.0 --dh none \
    --ca ca.pem --cert server.pem --key server.key --disable-dco --log /tmp/server.log
cat >client.ovpn <<'END'
client
dev tun
proto udp
remote 198.51.100.1 1194
remote-cert-tls server
route 10.24.0.0 255.255.255.0
END
for item in ca:ca.pem cert:client.pem key:client.key; do
    name=${item%:*}
    { echo "<$name>"; cat "${item#*:}"; echo "</$name>"; } >>client.ovpn
done
cd /provider
python3 -I - <<'PY'
from pathlib import Path
__file__="/provider/test_provider.py"
__name__="isolate"
exec(Path(__file__).read_text())
client=NM.Client.new(None)
p=sample("open_vpn")
p.update(inspect_file("/tmp/client.ovpn"))
baseline=ip_json("route","show","default")
start(client,p,{})
fresh = NM.Client.new(None)
state=status(fresh,[p])["rows"][p["id"]]
assert state["state"]=="up", state
assert state["interface"]==device_name(p)
assert ip_json("route","show","default")==baseline
assert ip_json("route","get","10.24.0.1","oif",device_name(p))[0]["dev"]==device_name(p)
subprocess.run(["ping","-n","-c","1","-W","2","-I",device_name(p),"10.24.0.1"],check=True)
stop(fresh,p)
print("Imported OpenVPN profile connected through NetworkManager to its isolated TLS peer.")
PY
