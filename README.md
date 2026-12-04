<p align="center">
  <img src="assets/openpulse5-logo.svg" alt="" width="116" height="116">
</p>
<h1 align="center">OpenPulse5</h1>
<p align="center"><strong>A desktop lighting controller for the JBL Pulse 5.</strong><br>
The original GTK4 and Libadwaita interface, now written in Rust.</p>
<p align="center">
  <a href="https://github.com/Andreas154/OpenPulse-5/releases"><img alt="Downloads and release notes" src="https://img.shields.io/badge/download-GitHub%20Releases-ff3f75?style=flat-square"></a>
  <a href="https://github.com/Andreas154/OpenPulse-5/actions/workflows/build.yml"><img alt="Build and package status" src="https://img.shields.io/github/actions/workflow/status/Andreas154/OpenPulse-5/build.yml?style=flat-square"></a>
</p>

## Make it yours

Change themes or select individual patterns. Paint the Canvas with a solid color,
set a color loop, or adjust the body lights and bass ring separately. The app also
controls brightness, tempo, ambient lighting and feedback tones, and can request
the speaker’s battery level. It controls lighting, not audio playback.

<p align="center">
  <img src="docs/desktop.webp" alt="OpenPulse5 desktop preview showing the color wheel, brightness and light-show presets" width="900">
</p>

## Downloads and Bluetooth support

Get the package for your system from [GitHub Releases](https://github.com/Andreas154/OpenPulse-5/releases).
The app is fully compiled in Rust and no longer requires Python. It retains the original GTK4 and Libadwaita interface.

| Platform | Download | Hardware control |
| --- | --- | --- |
| Debian 13+ / Ubuntu 24.04+, x86-64 | `.deb` | Linux Bluetooth Classic via BlueZ; Rust hardware QA pending |
| Fedora, x86-64 | `.rpm` | Linux Bluetooth Classic via BlueZ; Rust hardware QA pending |
| macOS, Apple Silicon / Intel | `.dmg` for Apple Silicon or Intel | Experimental Bluetooth Classic support; real-speaker QA pending |

On Debian or Ubuntu, install with `sudo apt install ./openpulse5_*_amd64.deb`;
on Fedora use `sudo dnf install ./openpulse5-*.x86_64.rpm`. Use a normal desktop
session with Bluetooth enabled. The Linux packages install the required GTK libraries. A package build does not verify a real speaker connection.

On macOS, install the GTK runtime with `brew install libadwaita adwaita-icon-theme`.
Open the DMG and drag **OpenPulse5.app** into **Applications**. The DMG is the
downloadable disk image; the app inside is what you launch. Allow Bluetooth
access if prompted. The bundle is ad-hoc signed, not Apple-notarized. macOS
startup is verified in CI; controlling a physical speaker on macOS is experimental.

## Start here

1. Pair the JBL Pulse 5 in your operating system’s Bluetooth settings. Close the JBL phone app if it already has a control connection.
2. Open **OpenPulse5** and choose the speaker from the device list.
3. Pick a theme, change the color, or adjust the two light zones.

| Shortcut | Action |
| --- | --- |
| Ctrl + 1 through 6 | Switch themes |
| Ctrl + L | Toggle lighting |
| Ctrl + Up / Down | Adjust brightness |
| Ctrl + R | Reconnect |
| Ctrl + Q | Quit |

## Build or contribute

Install Rust with Cargo and the development dependencies for your platform:

| Platform | Dependencies |
| --- | --- |
| CachyOS / Arch | `sudo pacman -S --needed base-devel pkgconf gtk4 libadwaita bluez` |
| Debian 13+ / Ubuntu 24.04+ | `sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev bluez` |
| Fedora | `sudo dnf install gcc pkgconf-pkg-config gtk4-devel libadwaita-devel bluez` |
| macOS | Install the Xcode command line tools with `xcode-select --install`, then `brew install pkgconf libadwaita adwaita-icon-theme` |

```sh
git clone https://github.com/Andreas154/OpenPulse-5.git
cd OpenPulse-5
./scripts/build-from-source.sh
./target/release/openpulse5 --preview
```

Omit `--preview` to connect to a paired speaker. Run `cargo test --locked` for
the offline protocol and UI tests. Release packaging instructions are in
[docs/release.md](docs/release.md).

See [the protocol notes](docs/protocol.md) for what the speaker actually receives.
The [original Python version](https://github.com/Andreas154/OpenPulse-5/tree/aa36840)
was hardware-tested on CachyOS. That result does not transfer to the Rust port.
When filing a Bluetooth issue, list the operating system, speaker firmware,
and which control failed; please omit Bluetooth addresses and raw packet captures.

Unofficial community project. OpenPulse5 is not affiliated with JBL or Harman.
The source is publicly visible; this repository does not yet specify a redistribution license.
