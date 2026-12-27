#!/bin/bash
set -euo pipefail
[[ $$ = 1 && -f /run/fixture-isolated ]]
ulimit -c 0
umask 022
cd /tmp
kind="$1"
hostname vpn-lab
ip link set lo up
dbus-daemon --system --fork --nopidfile 2>/tmp/bus.log
cat >/tmp/nm.conf <<'EOF'
[main]
plugins=keyfile
auth-polkit=false
dns=none
rc-manager=unmanaged
no-auto-default=*
configure-and-quit=no
[logging]
backend=syslog
[connectivity]
enabled=false
[keyfile]
path=/run/nm-connections
unmanaged-devices=interface-name:dummy
EOF
NetworkManager --no-daemon --log-level=WARN --config=/tmp/nm.conf --log-domains=VPN,DEVICE,CORE > /tmp/nm.log 2>&1 &
python3 -I - <<'PY'
import time,subprocess
for _ in range(80):
 if subprocess.run(["nmcli","-t","general"],capture_output=True).returncode==0:break
 time.sleep(.04)
else:raise SystemExit(1)
PY
ip netns add server
server_net(){ nsenter --net=/run/netns/server -- "$@"; }
ip link add uplink type veth peer name wan
ip link set wan netns server
server_net ip link set lo up
server_net ip address add 198.51.100.1/24 dev wan
server_net ip link set wan up
nmcli connection add type ethernet ifname uplink con-name fixture ipv4.method manual \
    ipv4.addresses 198.51.100.2/24 ipv4.gateway 198.51.100.1 ipv6.method disabled
python3 -I - <<'PY'
import subprocess,time
for _ in range(65):
 if b"uplink" in subprocess.check_output(["nmcli","-t","device","status"]):break
 time.sleep(.05)
else:raise RuntimeError("NetworkManager failed to discover the test uplink")
PY
nmcli --wait 12 connection up fixture
umask 077
openssl req -new -newkey rsa:2048 -nodes -x509 -days 1 -subj /CN=FixtureTestCA \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" \
    -keyout ca.key -out ca.pem 2>/dev/null
openssl req -new -newkey rsa:2048 -nodes -subj "/CN=gateway.lab" \
    -keyout server.key -out server.csr 2>/dev/null
printf 'basicConstraints=CA:FALSE\nkeyUsage=digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:gateway.lab,IP:198.51.100.1\n' > role.conf
openssl x509 -req -days 1 -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial \
    -extfile role.conf -out server.pem 2>/dev/null
chmod 644 ca.pem server.pem
touch /etc/ssl/certs/ca-certificates.crt
openssl req -new -newkey rsa:2048 -nodes -x509 -days 1 -subj /CN=UnrelatedTestCA \
    -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" \
    -keyout wrong.key -out other.pem 2>/dev/null
chmod 644 other.pem
openssl rand -hex 16 > acct
openssl rand -hex 24 > machine
server_net ip address add 10.24.9.42/32 dev lo
server_net python3 -I -u -c '
import socket, ipaddress
with socket.socket() as s:
    s.bind(("10.24.9.42", 3389))
    s.listen()
    while True:
        c, addr = s.accept()
        with c:
            if ipaddress.ip_address(addr[0]) in ipaddress.ip_network("10.24.0.0/15"):
                c.sendall(addr[0].encode())
' &
# Each tunnel terminates in a second network namespace. Only accept
# probes sent from a tunnel address.
case "$kind" in
fortinet|gp|f5)
# The official OpenConnect test servers exercise sign-in only. Pin the test
# version and run the fixture as nobody, with a private key made for this run.
case "$kind" in
    fortinet) digest=43fd1df67dad25dd333fde2bdd44aa7d60f247e602a436b9c4e86de040bb9fc1 ;;
    gp) digest=b74a24822acc6012de59a81f7c1e7de80ec0efc9a09c54815bc5c3efafe614bc ;;
    f5) digest=d3fa9fecd35e9f935ce4de0f7007de8bfdc6906fd8b1709a04081342f8456747 ;;
esac
fixture="/usr/share/optinel-test/fake-$kind-server.py"
printf '%s  %s\n' "$digest" "$fixture" | sha256sum -c -
# Current Werkzeug requires text cookie values. Disable the Flask reloader.
sed -E -e 's/debug=(True|app.config\[.DEBUG.\])/debug=False/g' \
       -e '/set_cookie.*cookify/s/\)$/.decode("ascii"))/' "$fixture" > /tmp/fixture.py
if [[ $kind = gp ]]; then
    # The GP fixture normally expects one process to keep Flask's session
    # cookie. An NM launch starts a second client with only the gateway
    # credentials. Index issued lab sessions by their GP authcookie so the
    # original fixture can check the login parameters in the second request.
    sed -i '/^app.run(/,$d' /tmp/fixture.py
    cat >> /tmp/fixture.py <<'PY'
issued = {}

@app.after_request
def track_login(response):
    if request.path == "/ssl-vpn/login.esp" and session.get("authcookie"):
        issued[session["authcookie"]] = dict(session)
    return response

@app.before_request
def resume_login():
    if request.path == "/ssl-vpn/getconfig.esp":
        login = issued.pop(request.form.get("authcookie"), None)
        if not login:
            abort(403)
        session.update(login)

app.run(host=host, port=int(port), debug=False, ssl_context=context)
PY
fi
chmod 644 /tmp/fixture.py
chown nobody:nogroup /tmp/server.key
port=4443
server_net setpriv --reuid=65534 --regid=65534 --clear-groups --no-new-privs \
    python3 -I /tmp/fixture.py 198.51.100.1 "$port" /tmp/server.pem /tmp/server.key >/tmp/server.log 2>&1 &
;;
anyconnect)
cat > /tmp/ocserv.conf <<'EOF'
auth = "plain[passwd=/tmp/ocpasswd]"
tcp-port = 4443
udp-port = 4443
listen-host = 198.51.100.1
run-as-user = ocserv
run-as-group = ocserv
socket-file = /run/ocserv-socket
pid-file = /run/ocserv.pid
server-cert = /tmp/server.pem
server-key = /tmp/server.key
isolate-workers = false
max-clients = 4
keepalive = 30
dpd = 30
auth-timeout = 20
cookie-timeout = 60
device = vpns
ipv4-network = 10.24.0.0
ipv4-netmask = 255.255.255.0
route = 10.24.0.0/255.255.255.0
dns = 10.24.0.1
cisco-client-compat = true
EOF
printf 'labuser:*:%s\n' "$(openssl passwd -6 -stdin < /tmp/acct)" >/tmp/ocpasswd
server_net ocserv -f -c /tmp/ocserv.conf -d 1 >/tmp/server.log 2>&1 &
port=4443
;;
sstp)
mkdir /run/sstpc
chown sstpc:sstpc /run/sstpc
printf 'labuser * "%s" 10.24.3.1\n' "$(cat acct)" >/etc/ppp/chap-secrets
cat >/etc/accel-ppp.conf <<'EOF'
[modules]
log_file
auth_mschap_v2
chap-secrets
sstp
[core]
thread-count=2
[ppp]
mtu=1400
mru=1400
ipv4=require
ipv6=deny
[sstp]
bind=198.51.100.1
port=443
accept=ssl
ssl-protocol=tls1.2,tls1.3
ssl-pemfile=/tmp/server.pem
ssl-keyfile=/tmp/server.key
cert-hash-proto=sha256
host-name=gateway.lab
verbose=1
[client-ip-range]
198.51.100.2/32
[chap-secrets]
gw-ip-address=10.24.0.1
chap-secrets=/etc/ppp/chap-secrets
[log]
log-file=/tmp/ppp.log
level=4
EOF
server_net accel-pppd -c /etc/accel-ppp.conf >/tmp/server.log 2>&1 &
port=443
;;
l2tp)
cat >server.conf <<'EOF'
config setup
    uniqueids=no

conn lab
    keyexchange=ikev1
    type=transport
    authby=secret
    left=198.51.100.1
    leftprotoport=17/1701
    right=%any
    rightprotoport=17/%any
    auto=add
EOF
printf ': PSK "%s"\n' "$(cat machine)" > server.secrets
printf 'labuser * "%s" *\n' "$(cat acct)" >/etc/ppp/chap-secrets
cat > /tmp/lns.conf <<'EOF'
[global]
listen-addr = 198.51.100.1
[lns default]
ip range = 10.24.0.5-10.24.0.16
local ip = 10.24.0.1
name = fixture
require authentication = yes
length bit = yes
pppoptfile = /tmp/server-ppp
ppp debug = no
EOF
cat >/tmp/server-ppp <<'EOF'
auth
require-mschap-v2
ms-dns 10.24.0.1
mtu 1380
mru 1380
noipv6
nobsdcomp
nodeflate
noccp
logfile /tmp/ppp.log
EOF
;;
ikev2)
mkdir -p /etc/ipsec.d/{cacerts,certs,private}
cp /tmp/server.pem /etc/ipsec.d/certs/
cp /tmp/ca.pem /etc/ipsec.d/cacerts/
cp /tmp/server.key /etc/ipsec.d/private/
cat >server.conf <<'EOF'
config setup
    uniqueids=no
conn lab
    keyexchange=ikev2
    left=198.51.100.1
    leftid=@gateway.lab
    leftauth=pubkey
    leftcert=server.pem
    leftsendcert=always
    leftsubnet=10.24.0.0/16
    right=%any
    rightauth=eap-mschapv2
    eap_identity=%identity
    rightsourceip=10.25.0.0/24
    rightdns=10.24.0.1
    auto=add
EOF
printf ': RSA server.key\nlabuser : EAP "%s"\n' "$(cat acct)" >server.secrets
server_net ip addr add 10.24.0.1/32 dev lo
;;
esac
if [[ $kind = ikev2 || $kind = l2tp ]]; then
    server_net unshare --mount --propagation unchanged bash /lab/ipsec.sh >/tmp/daemon.log 2>&1 &
fi
python3 -I - "${port:-}" <<'PY'
from pathlib import Path
import subprocess
import sys
import time

port = sys.argv[1]
for _ in range(180):
    if not port and Path("/tmp/ready").exists():
        break
    if port:
        sockets = subprocess.check_output(["nsenter", "--net=/run/netns/server", "ss", "-lnt"])
        if b":" + port.encode() + b" " in sockets:
            break
    time.sleep(.05)
else:
    raise RuntimeError("Local gateway did not start. Check the server packages.")
PY
python3 -I /lab/verify.py "$kind"
