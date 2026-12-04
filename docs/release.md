# Release checklist

- Bump Cargo.toml, update Cargo.lock, and create `docs/release-notes-vX.Y.Z.md`.
- Run `./scripts/build-from-source.sh` and `cargo test --locked`.
- CI makes Debian and Fedora packages and native Apple Silicon and Intel macOS
  disk images. A normal main-branch push runs builds but does not publish.
- On Arch/CachyOS, run `./packaging/arch.sh BINARY VERSION dist` with the verified
  x86-64 Linux release binary. This uses makepkg (install base-devel and the
  package's dependencies on the build machine). For v0.2.0, the Arch package
  uses the exact same executable as the Ubuntu-built DEB.
- Check all five platform files and a SHA256SUMS.txt entry for each one before
  publishing. The macOS DMG contains an ad-hoc-signed, non-notarized app and
  instructions for the Homebrew GTK runtime.
- A build or preview-window launch is not a real Bluetooth hardware test.
