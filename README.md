<p align="center">
  <img src="assets/openpulse5-logo.svg" alt="" width="96" height="96">
</p>
<h1 align="center">OpenPulse5</h1>
<p align="center">Change the lights on your <strong>JBL Pulse 5</strong> from your Linux or Mac desktop.</p>
<p align="center">
  <a href="https://github.com/Andreas154/OpenPulse-5/releases/latest"><strong>↓ Download the latest release</strong></a>
  · <a href="#get-started">Get started</a>
</p>

![OpenPulse5 in preview mode: six light-show themes, a color wheel, brightness, and separate controls for the body and bass ring](docs/desktop.webp)

Choose a light show, pick a color, or turn the lights down without reaching for your phone. OpenPulse5 talks directly to your paired speaker over Bluetooth. It controls the **lights**, not music playback, volume, or EQ.

## Download and install

| Your computer | Download v0.2.0 |
| --- | --- |
| **Arch Linux / CachyOS**, current x86-64 | [Arch package (.pkg.tar.zst)](https://github.com/Andreas154/OpenPulse-5/releases/download/v0.2.0/openpulse5-0.2.0-1-x86_64.pkg.tar.zst) |
| **Debian 13+ / Ubuntu 24.04+**, x86-64 | [Debian / Ubuntu package (.deb)](https://github.com/Andreas154/OpenPulse-5/releases/download/v0.2.0/openpulse5_0.2.0_amd64.deb) |
| **Fedora 44 or 45**, x86-64 | [Fedora package (.rpm)](https://github.com/Andreas154/OpenPulse-5/releases/download/v0.2.0/openpulse5-0.2.0-1.x86_64.rpm) |
| **macOS 15 Sequoia or later**, Apple Silicon | [Mac with an Apple M-series chip (.dmg)](https://github.com/Andreas154/OpenPulse-5/releases/download/v0.2.0/OpenPulse5-0.2.0-macos-arm64.dmg) |
| **macOS 15 Sequoia or later**, Intel | [Mac with an Intel processor (.dmg)](https://github.com/Andreas154/OpenPulse-5/releases/download/v0.2.0/OpenPulse5-0.2.0-macos-x64.dmg) |

On **Linux**, open a terminal in your Downloads folder and use the command for your system:

```sh
# Arch / CachyOS
sudo pacman -U ./openpulse5-0.2.0-1-x86_64.pkg.tar.zst

# Debian / Ubuntu
sudo apt install ./openpulse5_0.2.0_amd64.deb

# Fedora
sudo dnf install ./openpulse5-0.2.0-1.x86_64.rpm
```

On **macOS**, install [Homebrew](https://brew.sh/) if needed, then run `brew install libadwaita adwaita-icon-theme`. Open the DMG for your chip and drag **OpenPulse5** into **Applications**. Allow Bluetooth access if prompted. The app is not Apple-notarized, so macOS may ask you to approve it in **System Settings → Privacy & Security**.

The Arch package was checked on CachyOS and the Linux app was launched on Ubuntu 24.04. Fedora 44 and 45 provide the required libraries; this RPM has not been launch-tested on Fedora. Both DMGs were launch-tested on macOS 15. Control of a physical speaker on Mac is **experimental**. There is no Windows build.

## Get started

1. **Pair your JBL Pulse 5** in your computer's Bluetooth settings.
2. **Open OpenPulse5.** If the speaker doesn't connect, close the JBL Portable app on your phone and use the reconnect button in OpenPulse5.
3. **Choose a theme or make your own.** Set a solid color or a color loop, adjust brightness and tempo, or turn the body and bass ring on or off separately.

Don't have the speaker nearby? Run `openpulse5 --preview` on Linux or `/Applications/OpenPulse5.app/Contents/MacOS/openpulse5 --preview` on macOS to try the controls without Bluetooth.

<details>
<summary>See the color controls up close</summary>

![OpenPulse5 preview with the Canvas color wheel and color loop controls expanded](docs/color-controls.webp)

</details>

## Build from source

Install Rust with Cargo and your system's GTK4 and libadwaita development packages. The [build guide](docs/build.md) has the exact commands for each system.

```sh
git clone https://github.com/Andreas154/OpenPulse-5.git
cd OpenPulse-5
./scripts/build-from-source.sh
./target/release/openpulse5 --preview
```

[Report a problem](https://github.com/Andreas154/OpenPulse-5/issues) · [File checksums](https://github.com/Andreas154/OpenPulse-5/releases/download/v0.2.0/SHA256SUMS.txt)

Unofficial project. Not affiliated with JBL or Harman.

## How the Bluetooth protocol works

Curious what the app sends when you pick a color? The [Pulse 5 protocol guide](docs/protocol.md)
walks through a real RGB write, Canvas patterns, and the messages the speaker sends back.
