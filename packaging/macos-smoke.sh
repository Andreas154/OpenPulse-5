#!/usr/bin/env bash
# Verify the shipped disk image and launch a copy, as Finder users will.
set -euo pipefail
image=${1:?pass the finished .dmg}
version=${2:?pass a version}
test "$(uname -s)" = Darwin
scratch=$(mktemp -d)
mount="$scratch/mounted"
child=''
attached=''
cleanup() {
  local ret=$?
  if [[ -n "$child" ]]; then
    kill "$child" 2>/dev/null || true
    wait "$child" 2>/dev/null || true
  fi
  if [[ -n "$attached" ]]; then
    # Never rm across a still-mounted image.
    if ! hdiutil detach -quiet "$mount"; then
      echo "Could not detach $mount" >&2
      return 1
    fi
  fi
  rm -rf "$scratch"
  return "$ret"
}
trap cleanup EXIT
mkdir "$mount" "$scratch/home"
hdiutil verify -quiet "$image"
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$mount" "$image"
attached=yes
[[ "$(readlink "$mount/Applications")" == /Applications ]]
test -s "$mount/READ-ME-FIRST.txt"
ditto "$mount/OpenPulse5.app" "$scratch/OpenPulse5.app"
hdiutil detach -quiet "$mount"
attached=''
app="$scratch/OpenPulse5.app"
plutil -lint "$app/Contents/Info.plist"
codesign --verify --deep --strict "$app"
exe="$app/Contents/MacOS/openpulse5"
[[ "$("$exe" --version)" == "OpenPulse5 $version" ]]
HOME="$scratch/home" GSETTINGS_BACKEND=memory "$exe" --preview > "$scratch/preview.log" 2>&1 &
child=$!
sleep 8
if ! kill -0 "$child" 2>/dev/null; then
  cat "$scratch/preview.log" >&2
  echo "Packaged GTK preview exited unexpectedly" >&2
  exit 1
fi
printf 'Packaged OpenPulse5 %s GTK preview is running\n' "$version"
