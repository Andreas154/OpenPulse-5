#!/usr/bin/env bash
# Package a verified x86-64 OpenPulse5 release binary for pacman.
set -euo pipefail
export LC_ALL=C
bin=$(realpath "${1:?usage: packaging/arch.sh BINARY VERSION OUTPUT_DIR}")
version=${2:?version required}
out=$(mkdir -p "${3:?output directory required}" && realpath "$3")
root=$(cd "$(dirname "$0")/.." && pwd)
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ $(uname -m) == x86_64 ]]
readelf -h "$bin" | grep -q 'Advanced Micro Devices X86-64'
libc_min=$(objdump -T "$bin" | sed -nE '/\*UND\*/s/.*\(GLIBC_([0-9.]+)\).*/\1/p' | sort -V | tail -n1)
test -n "$libc_min"
test "$("$bin" --version)" = "OpenPulse5 $version"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
id=io.github.Andreas154.OpenPulse5
install -m755 "$bin" "$tmp/openpulse5"
install -m644 "$root/packaging/$id.desktop" "$tmp/openpulse5.desktop"
install -m644 "$root/assets/openpulse5-logo.svg" "$tmp/openpulse5.svg"
cat > "$tmp/PKGBUILD" <<EOF
pkgname=openpulse5
pkgver=$version
pkgrel=1
pkgdesc='Desktop lighting controller for the JBL Pulse 5'
arch=('x86_64')
url='https://github.com/Andreas154/OpenPulse-5'
license=('custom:unspecified')
depends=('glibc>=$libc_min' 'gcc-libs' 'gtk4' 'libadwaita>=1.4' 'adwaita-icon-theme' 'bluez' 'bluez-utils')
options=('!strip' '!debug')
source=('openpulse5' 'openpulse5.desktop' 'openpulse5.svg')
sha256sums=('$(sha256sum "$tmp/openpulse5" | cut -d' ' -f1)'
            '$(sha256sum "$tmp/openpulse5.desktop" | cut -d' ' -f1)'
            '$(sha256sum "$tmp/openpulse5.svg" | cut -d' ' -f1)')

package() {
    install -Dm755 "\$srcdir/openpulse5" "\$pkgdir/usr/bin/openpulse5"
    install -Dm644 "\$srcdir/openpulse5.desktop" "\$pkgdir/usr/share/applications/$id.desktop"
    install -Dm644 "\$srcdir/openpulse5.svg" "\$pkgdir/usr/share/icons/hicolor/scalable/apps/$id.svg"
}
EOF
(
    cd "$tmp"
    PKGDEST=$out PKGEXT='.pkg.tar.zst' makepkg --clean --force --noconfirm
)
test -s "$out/openpulse5-$version-1-x86_64.pkg.tar.zst"
