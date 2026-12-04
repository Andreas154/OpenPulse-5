#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
: "${1:?target binary required}"
: "${2:?release version required (without v)}"
: "${3:?output directory required}"
bin=$(realpath "$1")
version=$2
case "$version" in (*[!0-9.]*|'') echo 'Invalid version' >&2; exit 2;; esac
out=$(mkdir -p "$3" && realpath "$3")
root=$(cd "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
arch=${OPENPULSE_ARCH:-$(uname -m)}
case "$arch" in
  x86_64) deb_arch=amd64 ;;
  aarch64) deb_arch=arm64 ;;
  *) echo "Unsupported architecture: $arch" >&2; exit 2 ;;
esac
id=io.github.Andreas154.OpenPulse5
pkg="openpulse5_${version}_${deb_arch}"
stage="$scratch/$pkg"
install -Dm755 "$bin" "$stage/usr/bin/openpulse5"
install -Dm644 "$root/packaging/$id.desktop" "$stage/usr/share/applications/$id.desktop"
install -Dm644 "$root/assets/openpulse5-logo.svg" "$stage/usr/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$root/README.md" "$stage/usr/share/doc/openpulse5/README.md"
# Record the real libc floor of this binary, including developer-local package builds.
libc_min=$(objdump -T "$bin" | sed -nE '/\*UND\*/s/.*\(GLIBC_([0-9.]+)\).*/\1/p' | sort -V | tail -n1)
test -n "$libc_min"
mkdir -p "$stage/DEBIAN"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: openpulse5
Version: $version
Section: utils
Priority: optional
Architecture: $deb_arch
Maintainer: OpenPulse5 contributors <149875735+Andreas154@users.noreply.github.com>
Depends: libc6 (>= $libc_min), libgcc-s1, libgtk-4-1, libadwaita-1-0 (>= 1.4), adwaita-icon-theme, bluez
Homepage: https://github.com/Andreas154/OpenPulse-5
Description: Desktop lighting controller for the JBL Pulse 5
 OpenPulse5 is an unofficial native application for controlling the Pulse 5
 light show, colors, brightness, and effects over Bluetooth.
CONTROL
if command -v dpkg-deb >/dev/null; then
  dpkg-deb --root-owner-group --build "$stage" "$out/$pkg.deb"
else
  mkdir "$scratch/deb"
  printf '2.0\n' > "$scratch/deb/debian-binary"
  tar --owner=0 --group=0 -cJf "$scratch/deb/control.tar.xz" -C "$stage/DEBIAN" .
  tar --owner=0 --group=0 -cJf "$scratch/deb/data.tar.xz" -C "$stage" ./usr
  rm -f "$out/$pkg.deb"
  (cd "$scratch/deb"; ar rc "$out/$pkg.deb" debian-binary control.tar.xz data.tar.xz)
fi

if command -v rpmbuild >/dev/null; then
  rpmroot="$scratch/rpm"
  mkdir -p "$rpmroot"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
  cp -p "$bin" "$rpmroot/SOURCES/openpulse5"
  cp "$root/packaging/$id.desktop" "$rpmroot/SOURCES/$id.desktop"
  cp "$root/assets/openpulse5-logo.svg" "$rpmroot/SOURCES/$id.svg"
  cp "$root/README.md" "$rpmroot/SOURCES/README.md"
  rpmbuild -bb --define "_topdir $rpmroot" --define "pulse_version $version" --target "$arch" "$root/packaging/openpulse5.spec"
  cp "$rpmroot/RPMS/$arch/openpulse5-$version-1.$arch.rpm" "$out/"
else
  echo 'rpmbuild is not installed; the RPM was not built.' >&2
fi
