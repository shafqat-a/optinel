#!/usr/bin/env bash
# From a normal account, run one private gateway. No downloads or host daemons.
# The optional second argument is a trusted staged /usr with extra test packages.
set -euo pipefail
cd "$(dirname "$(realpath "$0")")/.."
case ${1:-} in
    l2tp|ikev2|sstp|anyconnect|fortinet|gp|f5) ;;
    *) echo "Usage: $0 {l2tp|ikev2|sstp|anyconnect|fortinet|gp|f5} [staged-usr]" >&2; exit 2 ;;
esac
if (( EUID != 0 )); then
    extra=""
    if [[ -n ${2:-} ]]; then
        extra=$(realpath "$2")
        [[ -d "$extra" && "$extra" =~ ^/[a-zA-Z0-9_./-]+$ ]]
    fi
    exec sudo -n unshare --pid --fork --mount --mount-proc --net --ipc --uts --kill-child \
        bash "$PWD/scripts/test-vpn-gateways.sh" "$1" "$(readlink /proc/self/ns/net)" "$extra"
fi
[[ $$ = 1 && $# = 3 && $(readlink /proc/self/ns/net) != "$2" ]]
mount --make-rprivate /
umask 022
mount -t sysfs sysfs /sys
mount -t tmpfs tmpfs /run
R=/run/fixture
mkdir -p "$R"/{usr,dev,proc,sys,run,var,tmp,root,etc/ssl/certs,etc/ppp,etc/NetworkManager,etc/ipsec.d,etc/ocserv,etc/xl2tpd,provider,lab}
chmod 1777 "$R/tmp"
if [[ -n "$3" ]]; then
    # NM only accepts plugin descriptions owned by root. Keep staged files
    # and their original permissions on the host untouched.
    mkdir /run/extra
    cp -r --no-preserve=ownership "$3/." /run/extra/
    mount -t overlay overlay -o "ro,lowerdir=/run/extra:/usr" "$R/usr"
else
    mount --bind /usr "$R/usr"
    mount -o remount,bind,ro "$R/usr"
fi
mount -t sysfs -o ro sysfs "$R/sys"
mount -t proc proc "$R/proc"
for d in bin sbin lib lib64;do ln -s "usr/$d" "$R/$d";done
for d in null full zero random urandom ppp net/tun tty;do
    if [[ -c /dev/$d ]]; then
        mkdir -p "$R/dev/$(dirname "$d")"
        touch "$R/dev/$d"
        mount --bind "/dev/$d" "$R/dev/$d"
    fi
done
mkdir "$R/dev/pts" "$R/dev/shm"
mount -t devpts devpts "$R/dev/pts" -o newinstance,ptmxmode=0666
ln -s pts/ptmx "$R/dev/ptmx"
ln -sfT /proc/self/fd "$R/dev/fd"
for i in stdin:0 stdout:1 stderr:2; do
    ln -s "/proc/self/fd/${i#*:}" "$R/dev/${i%:*}"
done
ln -s /run "$R/var/run"
ln -s /run/lock "$R/var/lock"
mkdir -p "$R"/{var/lib/{NetworkManager,ocserv},run/{dbus,lock,ppp,user/0},var/log,etc/dbus-1/system.d,etc/iproute2}
cat >"$R/etc/passwd" <<'USERS'
sstpc:x:106:106:fixture:/nonexistent:/usr/sbin/nologin
root:x:0:0:root:/root:/bin/bash
nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin
messagebus:x:101:101:messagebus:/nonexistent:/usr/sbin/nologin
ocserv:x:102:102:ocserv:/nonexistent:/usr/sbin/nologin
nm-openconnect:x:103:103:nm-openconnect:/nonexistent:/usr/sbin/nologin
_nm_l2tp:x:105:105:fixture:/nonexistent:/usr/sbin/nologin
USERS
printf '%s\n' root:x:0: sstpc:x:106: nogroup:x:65534: messagebus:x:101: ocserv:x:102: nm-openconnect:x:103: nm-openvpn:x:104: dip:x:30: netdev:x:108: > "$R/etc/group"
cp /etc/{protocols,services} "$R/etc/"
# Do not import the operator's profiles, IPsec configuration or trust anchors.
touch "$R/etc/ssl/openssl.cnf"
mkdir -p "$R/etc/ppp/peers"
if [[ $1 = ikev2 || $1 = l2tp ]]; then
    templates="$R/usr/share/strongswan/templates/config"
    mkdir -p "$R/etc/strongswan.d/charon"
    cp "$templates/strongswan.conf" "$R/etc/"
    cp "$templates/strongswan.d/"*.conf "$R/etc/strongswan.d/"
    cp "$templates/plugins/"*.conf "$R/etc/strongswan.d/charon/"
    if [[ $1 = ikev2 ]]; then
        install -m644 scripts/linux/zz-optinel.conf "$R/etc/strongswan.d/"
    fi
fi
touch "$R"/etc/{ipsec.secrets,ppp/options,ppp/pap-secrets,ppp/chap-secrets,resolv.conf}
chmod 600 "$R"/etc/{ipsec.secrets,ppp/pap-secrets,ppp/chap-secrets}
printf '127.0.0.1 localhost\n198.51.100.1 gateway.lab\n' > "$R/etc/hosts"
printf 'hosts: files\n' > "$R/etc/nsswitch.conf"
printf 'vpn-lab\n' > "$R/etc/hostname"
dbus-uuidgen > "$R/etc/machine-id"
cp crates/optinel_vpn/provider/*.py "$R/provider/"
cp scripts/vpn-lab/{servers.sh,ipsec.sh,verify.py} "$R/lab/"
touch "$R/run/fixture-isolated"
exec env -i PATH=/usr/sbin:/usr/bin:/bin:/sbin HOME=/root LANG=C.UTF-8 \
    chroot "$R" /bin/bash /lab/servers.sh "$1"
