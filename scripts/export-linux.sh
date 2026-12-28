#!/usr/bin/env bash
# Local Ubuntu amd64 export of the current commit, including its pinned extensions.
# Optinel (https://github.com/shafqat-a/optinel) was forked from NavOps
# (https://github.com/feigeCode/navop).
set -euo pipefail
umask 022
export LC_ALL=C
if [[ $# == 0 ]]; then
    set -- "$HOME/Downloads/Optinel"
fi
if [[ $# != 1 || "$1" == --help ]]; then
    echo "Usage: scripts/export-linux.sh [OUTPUT_DIRECTORY]"
    echo 'The default directory is ~/Downloads/Optinel.'
    echo "Build HEAD and verify a .deb, a portable app, a source archive and checksums."
    [[ ${1:-} == --help ]] && exit 0
    exit 2
fi
[[ $(dpkg --print-architecture) == amd64 && $(uname -m) == x86_64 ]] || {
    echo "Run this export on amd64 Ubuntu." >&2
    exit 1
}
for command in git cargo tar gzip dpkg-deb dpkg-shlibdeps desktop-file-validate sha256sum; do
    command -v "$command" >/dev/null || { echo "Missing $command" >&2; exit 1; }
done
mkdir -p -- "$1"
out=$(realpath "$1")
cache=$(realpath -m "${CARGO_TARGET_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/optinel-export/target}")
cd "$(dirname "$(realpath "$0")")/.."
commit=$(git rev-parse 'HEAD^{commit}')
ref=$(git rev-parse --short=8 "$commit")
version=$(git show "$commit":apps/optinel/Cargo.toml | sed -n 's/^version = "\([0-9.]*\)"/\1/p')
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
SOURCE_DATE_EPOCH=$(git show -s --format=%ct "$commit")
export SOURCE_DATE_EPOCH
revision=$(date -u -d "@$SOURCE_DATE_EPOCH" +%Y%m%d).$(git rev-list --count "$commit")
pkg_version=$version+git$revision.$ref
base=Optinel-$version-$ref
portable=$base-linux-amd64-portable
deb=optinel_${pkg_version}_amd64.deb
files=("$base-source.tar.gz" "$portable.tar.gz" "$deb" "$base.sha256")
for file in "${files[@]}"; do
    if [[ -e "$out/$file" || -L "$out/$file" ]]; then
        echo "Already exists $out/$file. Choose a fresh output directory." >&2
        exit 1
    fi
done
work=$(mktemp -d -- "$out/.optinel-export.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
src="$work/$base"
pkg="$work/pkg"
share="$pkg/usr/share"
docs="$share/doc/optinel"
app="$work/$portable"

archive() {
    tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" \
        -C "$work" -cf - "$1" | gzip -n -5 > "$work/$2.tar.gz"
}

snapshot_source() {
    local module
    module=$(git ls-tree "$commit" navop-extensions | awk '{print $3}')
    git -C navop-extensions cat-file -e "$module^{commit}" || {
        echo "Initialize navop-extensions at the commit recorded in HEAD." >&2
        return 1
    }
    mkdir "$src"
    git archive "$commit" | tar -xf - -C "$src"
    git -C navop-extensions archive "$module" | tar -xf - -C "$src/navop-extensions"
    test -s "$src/navop-extensions/README.md"
    test ! -e "$src/.env" && test ! -e "$src/.env.local" || return 1
    archive "$base" "$base-source"
}

build_desktop() (
    cd "$src"
    # Never pass service keys or development endpoints to a distributable binary.
    env -i HOME="$HOME" PATH="$PATH" USER="$(id -un)" LANG=C.UTF-8 \
        RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" \
        CARGO_TARGET_DIR="$cache" CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-3}" \
        CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-false}" \
        CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 \
        CARGO_PROFILE_RELEASE_OPT_LEVEL=2 RUSTFLAGS="--remap-path-prefix=$HOME=/build" \
        CFLAGS="-std=gnu99 -ffile-prefix-map=$HOME=/build" CXXFLAGS="-ffile-prefix-map=$HOME=/build" \
        cargo +1.97.0 build --locked --release -p optinel
)

stage_desktop() {
    local size
    install -Dm755 "$cache/release/optinel" "$pkg/usr/bin/optinel"
    install -Dm644 "$src/resources/linux/optinel.desktop" "$share/applications/optinel.desktop"
    install -Dm644 "$src/resources/linux/optinel.xml" "$share/mime/packages/optinel.xml"
    for size in 128 256 512; do
        install -Dm644 "$src/resources/linux/optinel-$size.png" \
            "$share/icons/hicolor/${size}x$size/apps/optinel.png"
    done
    mkdir -p "$docs/docs/apple-ui" "$docs/scripts/linux" "$app"
    install -m644 "$src"/{NOTICE,LICENSE-APACHE,NAVOP_LICENSE} "$docs/"
    install -m644 "$src/crates/core/assets/open-sans/OFL.txt" "$docs/OpenSans-OFL.txt"
    install -m644 "$src/docs/vpn.md" "$src/docs/onepassword.md" "$src/docs/lastpass.md" "$src/docs/vault-security.md" "$src/docs/mikrotik.md" "$docs/docs/"
    install -m644 "$src/LINUX.md" "$docs/README.md"
    install -Dm644 "$src/scripts/vpn-lab/README.md" "$docs/scripts/vpn-lab/README.md"
    mkdir -p "$docs/docs/design/vpn"
    install -m644 "$src/docs/design/vpn/preview.html" "$docs/docs/design/vpn/"
    install -m644 "$src"/docs/apple-ui/optinel-{1password,lastpass,mikrotik,create,drop,mixed,multi,picker,required}.png "$docs/docs/apple-ui/"
    install -m644 "$src/scripts/linux/zz-optinel.conf" "$docs/scripts/linux/"
    cp -a "$docs/." "$app/"
    install -m755 "$pkg/usr/bin/optinel" "$app/optinel"
    touch "$app/optinel.portable"
    archive "$portable" "$portable"
}

package_deb() (
    cd "$work"
    mkdir -p debian "$pkg/DEBIAN"
    cat >debian/control <<EOF
Source: optinel
Section: utils
Priority: optional
Maintainer: Optinel contributors <noreply@github.com>

Package: optinel
Architecture: amd64
Description: Optinel desktop
EOF
    deps=$(dpkg-shlibdeps -O -e"$pkg/usr/bin/optinel")
    [[ "$deps" == shlibs:Depends=*libc6* ]]
    cat >"$pkg/DEBIAN/control" <<EOF
Package: optinel
Version: $pkg_version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Optinel contributors <noreply@github.com>
Installed-Size: $(du -sk "$pkg/usr" | cut -f1)
Homepage: https://github.com/shafqat-a/optinel
Depends: ${deps#shlibs:Depends=}, libvulkan1, libfontconfig1, libx11-xcb1
Recommends: xdg-utils, ca-certificates
Suggests: gnome-keyring | kwallet6, 1password-cli, lastpass-cli (>= 1.6.2), python3-gi, gir1.2-nm-1.0, iproute2, bubblewrap, network-manager, network-manager-openvpn, network-manager-l2tp, network-manager-sstp, network-manager-strongswan, openconnect, network-manager-openconnect, network-manager-openconnect-gnome, vpnc-scripts
Description: Manage SSH, remote desktops, MikroTik routers, VPNs and databases
 Optinel was forked from NavOps. https://github.com/feigeCode/navop
EOF
    cat "$docs"/{NOTICE,LICENSE-APACHE,NAVOP_LICENSE,OpenSans-OFL.txt} >"$docs/copyright"
    dpkg-deb --root-owner-group --threads-max=2 -Zzstd -z9 --build "$pkg" "$deb"
)

echo "Exporting committed Optinel source $commit"
snapshot_source
build_desktop
stage_desktop
package_deb
cd "$work"
sha256sum "$base-source.tar.gz" "$portable.tar.gz" "$deb" > "$base.sha256"
"$src/scripts/test-export-linux.sh" "$work" "$base"
for file in "${files[@]}"; do
    mv -nT -- "$file" "$out/$file"
done
(cd "$out" && sha256sum --check --strict --quiet "$base.sha256")
echo "Exported to $out"
