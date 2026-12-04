#!/usr/bin/env bash
# Run in a native UCRT64 MSYS2 shell; the final installation does not need MSYS2.
set -euo pipefail
export LC_ALL=C
test "$MSYSTEM" = UCRT64
prefix=${MINGW_PREFIX:?missing MSYS2 prefix}
input=$(realpath "${1:?pass the Rust EXE}")
version=${2:?pass a version}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
out=$(mkdir -p "${3:?pass output directory}" && realpath "$3")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
pkg="$work/OpenPulse5"
system32="$(cygpath -u "$SYSTEMROOT")/System32"
mkdir -p "$pkg"/{bin,share/icons,share/glib-2.0/schemas}
install -m755 "$input" "$pkg/bin/OpenPulse5.exe"

# Put data in its normal relationship to bin/. Win32 GLib/GTK discover the prefix
# from their DLL at runtime, even after the whole tree is moved to another drive.
for theme in Adwaita hicolor; do
  cp -RL "$prefix/share/icons/$theme" "$pkg/share/icons/"
done
cp -RL "$prefix/share/mime" "$pkg/share/"
if [[ -d "$prefix/etc/fonts" ]]; then
  mkdir -p "$pkg/etc"; cp -RL "$prefix/etc/fonts" "$pkg/etc/"
fi
schemas=share/glib-2.0/schemas
cp "$prefix/$schemas"/*.xml "$pkg/$schemas/"
glib-compile-schemas.exe --strict "$pkg/$schemas"
test -s "$pkg/$schemas/gschemas.compiled"
for group in gtk40 gtk40-properties glib20 libadwaita; do
  while IFS= read -r -d '' mo; do
    rel=${mo#"$prefix/"}
    install -Dm644 "$mo" "$pkg/$rel"
  done < <(find "$prefix/share/locale" -name "$group.mo" -print0)
done

# Pixbuf modules are dlopened, so they will not be found in gtk4's PE imports.
# Rebuild the module cache with relative, portable paths (not C:\msys64\...).
abi=$(pkg-config --variable=gdk_pixbuf_binary_version gdk-pixbuf-2.0)
pix="lib/gdk-pixbuf-2.0/${abi:?missing pixbuf ABI}"
mkdir -p "$pkg/$pix/loaders"
loaders=("$prefix/$pix/loaders/"*.dll)
cp "${loaders[@]}" "$pkg/$pix/loaders/"
gdk-pixbuf-query-loaders.exe "${loaders[@]}" |
  awk -v prefix="$pix/loaders/" '
    { sub(/\r$/, "") }
    /^[[:space:]]*"[^"]+\.[dD][lL][lL]"[[:space:]]*$/ {
      module = $0
      sub(/^[[:space:]]*"/, "", module)
      sub(/"[[:space:]]*$/, "", module)
      gsub(/\\/, "/", module)
      sub(/^.*\//, "", module)
      if (module !~ /^[A-Za-z0-9._+-]+\.[dD][lL][lL]$/) exit 2
      print "\"" prefix module "\""
      next
    }
    { print }
  ' > "$pkg/$pix/loaders.cache"
mapfile -t cache_entries < <(grep -Ei '^[[:space:]]*"[^"]+\.dll"[[:space:]]*$' "$pkg/$pix/loaders.cache")
test "${#cache_entries[@]}" -eq "${#loaders[@]}"
for module in "${loaders[@]}"; do
  grep -Fxq "\"$pix/loaders/${module##*/}\"" "$pkg/$pix/loaders.cache" || {
    echo 'The pixbuf loader cache does not reference every bundled DLL by a relative path.' >&2
    exit 1
  }
done

# Traverse the actual PE import graph, including each dynamically loaded image
# module. Never copy Windows system DLLs, or silently accept a missing import.
declare -A seen=()
queue=("$pkg/bin/OpenPulse5.exe" "$pkg/$pix/loaders/"*.dll)
origins=("${loaders[@]}" "$prefix/share/icons/Adwaita/index.theme"
  "$prefix/share/icons/hicolor/index.theme" "$prefix/share/mime/packages/freedesktop.org.xml" "$prefix/$schemas/"*.xml)
i=0
while (( i < ${#queue[@]} )); do
  pe=${queue[i++]}
  deps=$(objdump -p "$pe" | sed -nE 's/^[[:space:]]*DLL Name: (.*[^[:space:]])[[:space:]]*$/\1/p')
  [[ -n "$deps" ]] || { echo "No import table in $pe" >&2; exit 1; }
  while IFS= read -r dll; do
    key=${dll,,}
    [[ -z ${seen[$key]+y} ]] || continue
    seen[$key]=1
    if [[ -f "$prefix/bin/$dll" ]]; then
      cp -L "$prefix/bin/$dll" "$pkg/bin/"
      queue+=("$pkg/bin/$dll")
      origins+=("$prefix/bin/$dll")
    elif [[ "$key" != api-ms-win-* && "$key" != ext-ms-win-* && ! -f "$system32/$dll" ]]; then
      echo "Missing native DLL: $dll (imported by $pe)" >&2; exit 1
    fi
  done <<< "$deps"
done
test -s "$pkg/bin/libgtk-4-1.dll"
test -s "$pkg/bin/libadwaita-1-0.dll"

# Keep original copyright notices and a version manifest for the shared runtimes.
notice="$pkg/share/licenses"
mkdir -p "$notice"
pacman -Qqo "${origins[@]}" | LC_ALL=C sort -u > "$work/owners"
while read -r owner; do
  pacman -Q "$owner" >> "$notice/MSYS2-PACKAGES.txt"
  dirname=${owner#mingw-w64-ucrt-x86_64-}
  if [[ -d "$prefix/share/licenses/$dirname" ]]; then
    cp -RL "$prefix/share/licenses/$dirname" "$notice/"
  fi
done < "$work/owners"
cp -RL "$prefix/share/licenses/common" "$notice/" 2>/dev/null || true
cat > "$pkg/READ-ME-FIRST.txt" <<'TXT'
OpenPulse5 for Windows x64
Extract this entire folder, then open bin\OpenPulse5.exe.
Do not move the EXE out of the bin folder. GTK and its resources are included.
Preview needs no speaker. Real speaker control on Windows uses the SSH bridge.
Runtime package versions are in share\licenses\MSYS2-PACKAGES.txt; sources and
build recipes are linked from https://packages.msys2.org/ for each package.
TXT
(cd "$work"; zip -q -r OpenPulse5.zip OpenPulse5)
mv -f "$work/OpenPulse5.zip" "$out/OpenPulse5-$version-windows-x64.zip"
