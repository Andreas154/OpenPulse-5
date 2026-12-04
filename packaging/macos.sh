#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:?target binary required}
version=${2:?release version required}
out=${3:?output directory required}
arch=${4:?target mac architecture required}
mkdir -p "$out"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
app="$scratch/OpenPulse5.app"
install -m755 -d "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$bin" "$app/Contents/MacOS/openpulse5"
cp "$root/packaging/Info.plist" "$app/Contents/Info.plist"
for prop in CFBundleVersion CFBundleShortVersionString; do
  /usr/libexec/PlistBuddy -c "Set $prop $version" "$app/Contents/Info.plist"
done
iconset="$scratch/OpenPulse5.iconset"
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" "$root/assets/openpulse5-logo.png" --out "$iconset/icon_${s}x${s}.png" >/dev/null
  sips -z "$((s*2))" "$((s*2))" "$root/assets/openpulse5-logo.png" --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil --convert icns "$iconset" --output "$app/Contents/Resources/OpenPulse5.icns"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
ditto -c -k --sequesterRsrc --keepParent "$app" "$out/OpenPulse5-$version-macos-$arch.zip"
