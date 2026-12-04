## Rust preview with the original interface

OpenPulse5 is now written in Rust and retains the original GTK4/Libadwaita
interface. No Python runtime is needed. The update includes the original color
wheel, lighting themes, patterns, brightness, and independent light zones.

- **Debian 13+ / Ubuntu 24.04+:** download the amd64 `.deb`.
- **Fedora:** download the x86-64 `.rpm`.
- **macOS:** choose the DMG for Apple Silicon or Intel and drag the app inside
  into Applications. First install the GTK runtime with
  `brew install libadwaita adwaita-icon-theme`. The app is ad-hoc signed, not
  notarized. macOS Bluetooth Classic control is experimental.

See the README for source builds and Bluetooth setup. Automated builds and
preview launches are not physical-speaker tests. Verify your download against
`SHA256SUMS.txt`.
