# Release checklist

- Bump Cargo.toml, run Cargo to update Cargo.lock, and create
  `docs/release-notes-vX.Y.Z.md` before releasing.
- Push a normal development branch and inspect its GitHub Actions build first.
- Only a deliberately created `release/vX.Y.Z` branch or a `vX.Y.Z` tag
  triggers release publication. The version must match Cargo.toml.
- The release job waits for all native build jobs, uploads five platform assets
  and SHA256SUMS.txt to a draft, then publishes it as a prerelease. Verify the
  full asset list after publication.
- Review Bluetooth limitations. A successful build, a smoke run, and a real
  speaker test are different evidence.
- macOS releases are ad-hoc signed, not notarized. Windows releases are unsigned.
