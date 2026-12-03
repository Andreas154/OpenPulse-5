# OpenPulse5

Open-source native Linux desktop lighting controller for the **JBL Pulse 5**, built with **GTK4 & Libadwaita**.

> **Disclosure:** This application and its Bluetooth protocol documentation were built using AI-assisted reverse engineering (**Antigravity**) and tested on real **JBL Pulse 5** hardware on **CachyOS / Arch Linux**. Bug reports, protocol additions, and pull requests are very welcome!

---

## Features

- **Native GTK4 / Libadwaita UI:** Adaptive two-column layout that scales smoothly to fullscreen, with Light & Dark mode support (`Adw.StyleManager`) and persistent settings (`~/.config/openpulse5/config.json`).
- **Light Show Themes & Sub-Patterns:**
  - **Nature:** Campfire, Aurora, Sea Wave, Universe
  - **Party:** Spin, Rhythm, Strobe, Geometry, Rainbow
  - **Spiritual:** Hover, Flow, Focus
  - **Cocktail:** Mojito, Fruit Gin, Tequila Sunrise, Cherry Margarita
  - **Weather:** Sky, Cloud, Rain, Snow, Storm *(includes one-click Restore All 5)*
  - **Canvas:** Nebula, Lullaby, Meadow, Marshmallow, Poetry + custom solid color painting
- **Color Studio:** Anti-aliased HSV Color Wheel with 60 fps puck glide, 8 quick color presets, live `#RRGGBB` hex readout, and **Color Loop** toggle.
- **Zones & Brightness:** Independent toggles for **Main Body** (360° light tube) and **Bass Ring** (bottom passive radiator), plus a 50 ms-throttled **Brightness** slider (`0x14`–`0x50`).
- **Playback & Speaker:** 3-speed **Tempo** selector (`Slow`, `Medium`, `Fast`), **Ambient Sound Light**, **Feedback Tone**, live **Battery** readout, and **Rename Speaker** (updates app title & BlueZ device alias).

---

## Installation (Arch / CachyOS)

Install the required system dependencies:

```bash
sudo pacman -S python python-gobject gtk4 libadwaita python-cairo bluez bluez-utils
```

Pair and connect your JBL Pulse 5 via Bluetooth, then run:

```bash
python3 openpulse5.py
```

Or launch **OpenPulse5** directly from your desktop application launcher (`~/.local/share/applications/openpulse5.desktop`).

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+1` – `Ctrl+6` | Switch Light Show themes (`Nature` through `Canvas`) |
| `Ctrl+L` | Toggle speaker lights on/off |
| `Ctrl+Up` / `Ctrl+Down` | Increase / decrease brightness |
| `Ctrl+R` | Reconnect Bluetooth L2CAP session |
| `Ctrl+Q` | Quit OpenPulse5 |

---

## Reverse-Engineered Bluetooth Protocol (JBL Pulse 5)

The JBL Pulse 5 uses **GATT / ATT over BR/EDR L2CAP PSM `0x001F`**:

- **Primary Service (`0x0201–0x0224`):** `65786365-6c70-6f69-6e74-2e636f6d0000`
- **Notify Characteristic (`0x0212`, CCCD `0x0214`):** `65786365-6c70-6f69-6e74-2e636f6d0001`
- **Write Characteristic (`0x0222`, Write Command `0x52`):** `65786365-6c70-6f69-6e74-2e636f6d0002`

| Feature | Command (`h=0x0222`) | Notes / Payloads |
|---|---|---|
| **Select Theme** | `aa 90 01 <theme>` | `01` Nature, `02` Party, `03` Spiritual, `04` Cocktail, `05` Weather, `c1` Canvas |
| **Select Sub-Pattern** | `aa 91 02 <theme> <pattern>` | Selects a single pattern without altering the theme playlist (Rx: `aa 88`) |
| **Canvas Preview** | `aa 92 01 c2 c1 00 <pid> <447B RGB>` | 454-byte frame for Canvas presets or custom solid colors |
| **Color & Playlist** | `aa 85 <len> <theme> 01 <cnt> <pids...> <loop> <R> <G> <B>` | Sets static RGB (`loop=00`) or Color Loop (`loop=01`) and enabled pattern list |
| **Zones & Brightness** | `aa 8a 03 <bri> <body_on> <bottom_on>` | Brightness `0x14` (20) – `0x50` (80); `body_on` / `bottom_on` `00` or `01` (Rx: `aa 8c`) |
| **Tempo** | `aa 8d 01 <speed>` | `01` Slow, `02` Medium, `03` Fast (Rx: `aa 8f`) |
| **Ambient Sound Light** | `aa 85 0a 03 01 03 0c 0a 0b 00 82 f2 86` | Dedicated ambient light pattern (`aa 8d 01 01` tempo) |
| **Feedback Tone** | `aa 67 01 <00/01>` | `00` Disable / `01` Enable button sound effects |
| **Battery Query** | `aa 13 02 00 44` | Rx `aa 12 03 00 44 <pct>` (e.g. `0x64` = 100%) |
