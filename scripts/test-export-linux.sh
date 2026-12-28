#!/usr/bin/env bash
# Validate the exported files without installing anything or starting a VPN.
set -euo pipefail
export LC_ALL=C
out=$(realpath "$1")
base=$(basename "$2" .sha256)
[[ "$base" =~ ^Optinel-[0-9.]+-[0-9a-f]{8,}$ ]]
work=$(mktemp -d -- "$out/.verify.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
cd "$out"
mapfile -t files < <(awk '{print $2}' "$base.sha256")
[[ ${#files[@]} == 3 ]]
[[ ${files[0]} == "$base-source.tar.gz" && ${files[1]} == "$base-linux-amd64-portable.tar.gz" ]]
deb=${files[2]}
[[ "$deb" =~ ^optinel_[0-9.]+[+]git[0-9.]+[.][a-f0-9]+_amd64.deb$ ]]
sha256sum --check --strict "$base.sha256"
[[ $(dpkg-deb -f "$deb" Package) == optinel ]]
[[ $(dpkg-deb -f "$deb" Architecture) == amd64 ]]
version=$(dpkg-deb -f "$deb" Version)
[[ "$deb" == "optinel_${version}_amd64.deb" ]]
[[ "$base" == "Optinel-${version%%+git*}-${version##*.}" ]]
suggests=$(dpkg-deb -f "$deb" Suggests)
for dep in iproute2 bubblewrap python3-gi gir1.2-nm-1.0 network-manager; do
    [[ ", $suggests, " == *", $dep, "* ]] || { echo "Missing VPN package suggestion: $dep" >&2; exit 1; }
done
[[ $(dpkg-deb -f "$deb" Depends) == *"libc6 ("* ]]
[[ $(dpkg-deb -f "$deb" Homepage) == https://github.com/shafqat-a/optinel ]]
dpkg-deb -R "$deb" "$work/pkg"
[[ ! -e "$work/pkg/DEBIAN/postinst" && ! -e "$work/pkg/etc" ]]
share="$work/pkg/usr/share"
desktop-file-validate "$share/applications/optinel.desktop"
for size in 128 256 512; do
    test -s "$share/icons/hicolor/${size}x$size/apps/optinel.png"
done
test -s "$share/mime/packages/optinel.xml"
tar -xzf "${files[0]}" -C "$work"
tar -xzf "${files[1]}" -C "$work"
src="$work/$base"
app="$work/$base-linux-amd64-portable"
test -f "$app/optinel.portable"
test -x "$app/optinel"
test -x "$work/pkg/usr/bin/optinel"
cmp "$app/optinel" "$work/pkg/usr/bin/optinel"
test -s "$src/navop-extensions/README.md"
test -s "$src/Cargo.lock"
test -x "$src/scripts/export-linux.sh"
for name in .git .env .env.local target; do test ! -e "$src/$name"; done
test ! -e "$app/data"
for file in NOTICE LICENSE-APACHE NAVOP_LICENSE; do
    cmp "$src/$file" "$app/$file"
    cmp "$src/$file" "$share/doc/optinel/$file"
done
cmp "$src/crates/core/assets/open-sans/OFL.txt" "$share/doc/optinel/OpenSans-OFL.txt"
cmp "$src/LINUX.md" "$share/doc/optinel/README.md"
cmp "$src/LINUX.md" "$app/README.md"
for path in docs/vault-security.md docs/mikrotik.md docs/lastpass.md docs/onepassword.md docs/vpn.md docs/design/vpn/preview.html scripts/vpn-lab/README.md \
    docs/apple-ui/optinel-{1password,lastpass,mikrotik,create,drop,mixed,multi,picker,required}.png; do
    cmp "$src/$path" "$share/doc/optinel/$path"
    cmp "$src/$path" "$app/$path"
done
cmp "$src/scripts/linux/zz-optinel.conf" "$share/doc/optinel/scripts/linux/zz-optinel.conf"
test -s "$src/crates/optinel_cascade/src/evp.c"
[[ $(dpkg-deb -f "$deb" Depends) == *libssl3* ]]
echo "Verified source, portable app, Debian package, launcher, licenses, OpenSSL, vault, MikroTik, LastPass, 1Password and VPN guides."
