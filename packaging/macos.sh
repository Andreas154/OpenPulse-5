#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
bin=${1:?target binary required}
version=${2:?release version required}
out=${3:?output directory required}
arch=${4:?target mac architecture required}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
case "$arch:$(uname -m)" in
  arm64:arm64|x64:x86_64) ;;
  *) echo "Refusing to package a DMG for $arch on $(uname -m)" >&2; exit 2 ;;
esac
test "$(uname -s)" = Darwin
mkdir -p "$out"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
payload="$scratch/download"
app="$payload/OpenPulse5.app"
mkdir -p "$payload"
cp "$root/packaging/macos-readme.txt" "$payload/READ-ME-FIRST.txt"
ln -s /Applications "$payload/Applications"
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
# Use stable opt links instead of Homebrew's versioned Cellar directory.
# This intentionally ships a Homebrew-backed bundle, not a standalone GTK runtime.
exe="$app/Contents/MacOS/openpulse5"
deps=$(otool -L "$exe")
printf '%s\n' "$deps"
grep -q 'libadwaita-1' <<< "$deps"
grep -q 'libgtk-4' <<< "$deps"
prefix=$(brew --prefix)
while read -r dep _; do
  case "$dep" in
    "$prefix"/Cellar/*)
      rel=${dep#"$prefix/Cellar/"}
      formula=${rel%%/*}
      after_name=${rel#*/}
      after_version=${after_name#*/}
      stable="$prefix/opt/$formula/$after_version"
      test -f "$stable"
      install_name_tool -change "$dep" "$stable" "$exe"
      ;;
  esac
done <<< "$deps"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
# UDZO is a compressed read-only DMG understood directly by Finder.
# Stage the image first so a failed hdiutil cannot leave an uploadable artifact.
hdiutil create -quiet -volname OpenPulse5 -srcfolder "$payload" -fs HFS+ \
  -format UDZO "$scratch/OpenPulse5.dmg"
mv -f "$scratch/OpenPulse5.dmg" "$out/OpenPulse5-$version-macos-$arch.dmg"
