# Build OpenPulse5 from source

Install [Rust with Cargo](https://rustup.rs/) and the platform build dependencies:

| Platform | Build dependencies |
| --- | --- |
| Arch / CachyOS | `sudo pacman -S --needed base-devel pkgconf gtk4 libadwaita bluez bluez-utils` |
| Debian / Ubuntu | `sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev bluez` |
| Fedora | `sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel bluez` |
| macOS | `xcode-select --install`, then `brew install pkgconf libadwaita adwaita-icon-theme` |

```sh
./scripts/build-from-source.sh
./target/release/openpulse5 --preview
cargo test --locked
```

Omit `--preview` when you want to connect to a real speaker. For Linux keep Bluetooth enabled and BlueZ running. When reporting Bluetooth problems, share your OS version, speaker firmware and the control that failed; omit Bluetooth addresses and raw packet captures.

See the [release checklist](release.md) for packaging and [protocol notes](protocol.md) for the Bluetooth implementation.
