OpenPulse5 for macOS

1. Open the .dmg disk image.
2. Drag OpenPulse5.app onto the Applications shortcut, then eject the image.
3. Before opening the app, install the GTK runtime with Homebrew:

     brew install libadwaita adwaita-icon-theme

The .dmg is the download and installation container; the .app is what runs
from Applications. GTK is not bundled. Choose arm64 for Apple Silicon and x64
for Intel; use native Homebrew (/opt/homebrew on Apple Silicon, /usr/local on
Intel). Both builds target macOS 15 or newer.

The app is ad-hoc signed, not Apple notarized. macOS may block the first
launch; review the notice in System Settings > Privacy & Security. Only
approve the app if you trust the source of the download.

Preview works without a speaker or a Bluetooth permission grant.
