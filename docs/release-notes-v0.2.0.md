## Rust preview

OpenPulse5 is now a compiled Rust desktop app. The light-show protocol was checked
against the original Python controller. It provides theme and sub-pattern selection,
Canvas colors, color loops, brightness and independent light zones, tempo, feedback
tones, and battery status. No Python or GTK runtime is needed.

- **Debian / Ubuntu:** download the amd64 `.deb`.
- **Fedora:** download the x86-64 `.rpm`.
- **macOS:** choose the app ZIP for Apple Silicon or Intel. Ad-hoc signed, not notarized. The Bluetooth Classic backend is experimental.
- **Windows:** download the unsigned x64 `.exe`. Speaker control requires the optional SSH bridge to a Bluetooth-capable Linux host. Direct Windows Bluetooth is not supported.

Package builds and automated tests do not verify a physical speaker on the Rust
port. See the README on the tag for setup and platform restrictions.
Compare your downloads with `SHA256SUMS.txt`.
