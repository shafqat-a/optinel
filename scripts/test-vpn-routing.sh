#!/usr/bin/env bash
# Never add interfaces to the caller's network. Only the isolated fixture needs privileges.
set -euo pipefail
cd "$(dirname "$(realpath "$0")")/.."
if [[ $EUID -ne 0 ]]; then
    export CARGO_HOME=${CARGO_HOME:-"$HOME/.cache/optinel-apple/cargo"}
    binary=$(cargo +1.97.0 --config .cargo/english.toml test --locked -p optinel_vpn \
        --test wireguard --no-run --message-format=json | python3 -c '
import json,sys
for line in sys.stdin:
    item=json.loads(line)
    if item.get("executable") and item["target"]["name"]=="wireguard":
        print(item["executable"])
    elif item.get("reason") == "compiler-message":
        print(item["message"]["rendered"],file=sys.stderr)')
    [[ -x "$binary" ]]
    exec sudo -n unshare --net --mount --pid --fork --mount-proc --kill-child \
        ./scripts/test-vpn-routing.sh "$binary" "$UID" "$(id -g)" "$(readlink /proc/self/ns/net)"
fi
[[ $# = 4 && $$ = 1 && $(readlink /proc/self/ns/net) != "$4" && "$2" -gt 0 ]]
mount --make-rprivate /
mount -t tmpfs tmpfs /run
mount -t sysfs sysfs /sys
umask 077
ip link set lo up
mkdir /run/fixture
mkfifo /run/fixture/{actions,acks}
chown -R "$2:$3" /run/fixture
for i in 1 2 3; do
    ns="peer$i"
    dev="navtest$i"
    ip netns add "$ns"
    ip link add "$dev" type wireguard
    ip link add server type wireguard
    wg genkey >/run/client
    wg genkey >/run/server
    cat /run/client | wg set "$dev" private-key /dev/stdin listen-port "$((51000+i))" \
        peer "$(wg pubkey </run/server)" allowed-ips 10.20.0.12/32,fd42::12/128 endpoint "127.0.0.1:$((52000+i))"
    cat /run/server | wg set server private-key /dev/stdin listen-port "$((52000+i))" \
        peer "$(wg pubkey </run/client)" allowed-ips "10.100.$i.1/32,fd01:$i::1/128" endpoint "127.0.0.1:$((51000+i))"
    ip link set server netns "$ns"
    ip -n "$ns" address add 10.20.0.12/32 dev server
    ip -n "$ns" -6 address add fd42::12/128 dev server nodad
    ip -n "$ns" link set server up
    ip -n "$ns" route add "10.100.$i.1/32" dev server
    ip -n "$ns" -6 route add "fd01:$i::1/128" dev server
    ip addr add "10.100.$i.1/32" dev "$dev" noprefixroute
    ip -6 addr add "fd01:$i::1/128" dev "$dev" nodad noprefixroute
    ip link set "$dev" up
    for family in -4 -6; do
        ip "$family" route add default dev "$dev" table "$((10000+i))"
        ip "$family" rule add oif "$dev" lookup "$((10000+i))" priority "$((10000+i))"
    done
    mkfifo "/run/ready$i"
    ip netns exec "$ns" python3 -I scripts/vpn-fixture.py "$i" "$2" "$3" >"/run/ready$i" &
    read -r ready <"/run/ready$i"
    [[ $ready = ready ]]
done
# Reverse-path filtering needs a default route. This device counts any leak.
ip link add unrelated type dummy
ip addr add 192.0.2.1/24 dev unrelated
ip -6 addr add 2001:db8::1/64 dev unrelated nodad
ip link set unrelated up
ip route add default dev unrelated
ip -6 route add default dev unrelated
ip route get 10.20.0.12 | rg -q 'dev unrelated'
ip -6 route get fd42::12 | rg -q 'dev unrelated'
counter=/sys/class/net/unrelated/statistics/tx_packets
before=$(cat "$counter")
(
    read -r action </run/fixture/actions
    [[ $action = drop ]]
    ip link del navtest1
    echo done >/run/fixture/acks
) &
OPTINEL_VPN_TEST=/run/fixture timeout 50 setpriv --reuid "$2" --regid "$3" --clear-groups --no-new-privs \
    "$1" --ignored --nocapture
[[ $(cat "$counter") = "$before" ]]
