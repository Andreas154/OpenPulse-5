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
| macOS, Apple Silicon / Intel | `.app` in a ZIP | Experimental Bluetooth Classic support; real-speaker QA pending |
| Windows, x86-64 | Portable ZIP with `.exe` and GTK runtime | Optional Linux bridge over SSH; no direct Windows Bluetooth control |

On Debian or Ubuntu, install with `sudo apt install ./openpulse5_*_amd64.deb`;
on Fedora use `sudo dnf install ./openpulse5-*.x86_64.rpm`. Use a normal desktop
session with Bluetooth enabled. The Linux packages install the required GTK libraries. A package build does not verify a real speaker connection.

On macOS, install the GTK runtime with `brew install libadwaita adwaita-icon-theme`, unzip the download, and open **OpenPulse5.app**. Allow Bluetooth access if prompted. The bundle is ad-hoc signed, not Apple-notarized. Windows
downloads are unsigned.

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

## Windows: control through a Linux bridge

Install this same release on a Linux computer near your speaker. Pair the Pulse 5
on Linux and confirm the Linux app can control it. The Linux computer must
already be reachable over SSH, with `openpulse5` on your remote user's PATH.
Use a trusted host and verify its SSH host key before proceeding. No desktop
session or public web endpoint is required on that computer.

Extract the whole Windows ZIP before running the EXE. From the extracted folder in PowerShell:

```powershell
$env:OPENPULSE_SSH_HOST = "pulse-linux" # Your existing SSH config alias
.\bin\OpenPulse5.exe
```

OpenPulse5 runs the fixed `openpulse5 --bridge-stdio` command through your
existing Windows OpenSSH client. It does not configure SSH, install a network
listener, or handle your credentials. Direct Windows Bluetooth is not included.
See [Bluetooth notes](docs/protocol.md) for why.

## Build or contribute

Install the development packages for GTK4 and Libadwaita 1.4 or newer, plus `pkg-config`.
On CachyOS or Arch: `sudo pacman -S gtk4 libadwaita pkgconf`.

```sh
cargo test --locked
cargo run --locked --release
```

See [the protocol notes](docs/protocol.md) for what the speaker actually receives.
The [original Python version](https://github.com/Andreas154/OpenPulse-5/tree/aa36840)
was hardware-tested on CachyOS. That result does not transfer to the Rust port.
When filing a Bluetooth issue, list the operating system, speaker firmware,
and which control failed; please omit Bluetooth addresses and raw packet captures.

Unofficial community project. OpenPulse5 is not affiliated with JBL or Harman.
The source is publicly visible; this repository does not yet specify a redistribution license.
