# Release checklist

- Bump Cargo.toml, update Cargo.lock, and create `docs/release-notes-vX.Y.Z.md`.
- Run `./scripts/build-from-source.sh` and `cargo test --locked`.
- CI makes Debian and Fedora packages and native Apple Silicon and Intel macOS
  disk images. A normal main-branch push runs builds but does not publish.
- Verify the four platform files and SHA256SUMS.txt before publishing. The macOS
  DMG contains an ad-hoc-signed, non-notarized app and instructions for the
  Homebrew GTK runtime.
- A build or preview-window launch is not a real Bluetooth hardware test.
