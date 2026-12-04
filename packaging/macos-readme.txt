OpenPulse5 for macOS

This .app uses Homebrew's GTK 4 runtime. Before opening the app, install the
runtime for the same architecture as the download:

  brew install libadwaita adwaita-icon-theme

Use the arm64 archive and /opt/homebrew on Apple Silicon; use the x64 archive
and /usr/local on Intel. The v0.2 binaries are built on macOS 15.
Drag OpenPulse5.app into Applications. This build is ad-hoc signed, not Apple
notarized. In System Settings > Privacy & Security you can review a blocked
launch. Preview does not require a speaker or a Bluetooth permission grant.
