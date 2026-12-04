#!/usr/bin/env bash
set -euo pipefail
case "$(uname -s)" in
  Linux|Darwin) ;;
  *) printf 'OpenPulse5 supports Linux and macOS.\n' >&2; exit 1 ;;
esac
repo=$(cd -- "$(dirname -- "$0")/.." && pwd)
cd "$repo"
if ! command -v cargo >/dev/null; then
  printf 'Cargo is missing. Install the Rust toolchain first.\n' >&2
  exit 1
fi
if ! command -v pkg-config >/dev/null || ! pkg-config --exists gtk4 'libadwaita-1 >= 1.4'; then
  printf 'GTK4 and Libadwaita 1.4+ development packages are required. See README.md.\n' >&2
  exit 1
fi
cargo build --locked --release "$@"
printf '\nBuilt OpenPulse5. For a test with no Bluetooth connection: ./target/release/openpulse5 --preview\n'
