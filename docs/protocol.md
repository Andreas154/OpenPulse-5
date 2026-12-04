# JBL Pulse 5 protocol notes

**Captured From:** Pixel 9a (GrapheneOS) + JBL Portable (`com.harman.ble.jbllink`)  
**Target Device:** JBL Pulse 5 (`andreas' JBL Pul`, Firmware `v0.7.5.7`)  
**Capture Window:** `2026-12-03 19:41:09` – `19:52:10` (`btsnoop_hci.log`, 206 BTATT packets)  
**Parser Note:** `tshark` (`wireshark-cli`) was not installed on this host, so `btatt_packets.txt` and `btatt_packets.json` were generated directly from `./captures/btsnoop_hci.log` via a Python HCI/L2CAP/ATT parser covering both BLE fixed CID `0x0004` and BR/EDR ATT PSM `0x001f`.

---

## 1. Transport & GATT Service / Characteristics

JBL Pulse 5 communicates via **GATT / ATT over BR/EDR L2CAP PSM `0x001f`** (L2CAP dynamic CIDs `0x004c` Rx / `0x0050` Tx).

| Role | Handle | UUID | ATT Opcode | Notes |
|---|---|---|---|---|
| **Primary Service** | `0x0201–0x0224` | `65786365-6c70-6f69-6e74-2e636f6d0000` | — | ASCII: `excelpoint.com\x00\x00` |
| **Notify Characteristic (Rx)** | `0x0212` | `65786365-6c70-6f69-6e74-2e636f6d0001` | `0x1b` (Handle Value Notification) | Speaker → Phone responses & state updates |
| **Write Characteristic (Tx)** | `0x0222` | `65786365-6c70-6f69-6e74-2e636f6d0002` | `0x52` (Write Command) | Phone → Speaker control commands |

*(Also present: `0x1801` Generic Attribute `0x0001–0x0012`, `0x1800` Generic Access `0x0101–0x0124`, and `0xfe2c` Google Fast Pair `0x0301–0x0362`.)*

---

## 2. Protocol Framing

All observed commands on `0x0222` and notifications on `0x0212` use the framing:

```text
AA <CMD_ID> <LEN> <PAYLOAD...>
```

*(Exception: `0x92` and `0x86` CANVAS pattern payloads use `AA <CMD_ID> 01 <SUB_CMD> ...` with 454–455 byte frames.)*

---

## 3. Command & Payload Summary Table

### A. Light Show Themes (`CMD 0x90` Tx / `CMD 0x87` Rx)

| # | UI Action | Tx Hex (`h=0x0222`) | Rx Notification (`h=0x0212`) | Decoded Meaning |
|---|---|---|---|---|
| 1 | Light Show: `NATURE` | `aa900101` | `aa870b01010402010403006df19e` | Select theme `0x01` (NATURE) |
| 2 | Light Show: `PARTY` | `aa900102` | `aa870c020105060805070901fabc03` | Select theme `0x02` (PARTY) |
| 3 | Light Show: `SPIRITUAL` | `aa900103` | `aa870a0301030b0a0c01ffffff` | Select theme `0x03` (SPIRITUAL) |
| 4 | Light Show: `COCKTAIL` | `aa900104` | `aa870b040204141316150100cbff` | Select theme `0x04` (COCKTAIL) |
| 5 | Light Show: `WEATHER` | `aa900105` | `aa870c0501050e110d0f1001f1fb04` | Select theme `0x05` (WEATHER) |
| 6 | Light Show: `CANVAS` | `aa9001c1` | `aa870cc10500000001000200030004` | Select theme `0xc1` (CANVAS) |

### B. Light Zones & Brightness (`CMD 0x8A` Tx / `CMD 0x8C` Rx)

Payload format: `aa 8a 03 <brightness> <body_on> <bottom_on>`

| # | UI Action | Tx Hex (`h=0x0222`) | Rx Notification (`h=0x0212`) | Decoded Meaning |
|---|---|---|---|---|
| 16 | `light_middle` OFF | `aa8a03500000` | `aa8c03500000` | Brightness=`0x50` (80), Body=`00`, Bottom=`00` |
| 17 | `light_middle` ON | `aa8a03500100` | `aa8c03500100` | Brightness=`0x50` (80), Body=`01`, Bottom=`00` |
| 18 | `light_right` ON | `aa8a03500101` | `aa8c03500101` | Brightness=`0x50` (80), Body=`01`, Bottom=`01` |
| 19 | `light_right` OFF | `aa8a03500100` | `aa8c03500100` | Brightness=`0x50` (80), Body=`01`, Bottom=`00` |
| 29 | Brightness `0%` | `aa8a03140100` | `aa8c03140100` | Brightness=`0x14` (20, min) |
| 30 | Brightness `50%` | `aa8a03320100` | `aa8c03320100` | Brightness=`0x32` (50, mid) |
| 31 | Brightness `100%` | `aa8a03500100` | `aa8c03500100` | Brightness=`0x50` (80, max) |

### C. Color Picker & Color Loop (`CMD 0x85` Tx / `CMD 0x87` Rx)

Payload format (on `NATURE` theme): `aa 85 0b 01 01 04 02 01 03 04 <color_loop> <R> <G> <B>`

| # | UI Action | Tx Hex (`h=0x0222`) | Rx Notification (`h=0x0212`) | Decoded Meaning |
|---|---|---|---|---|
| 22 | Color Wheel Top (12 o'clock) | `aa850b0101040201030400ff5413` | `aa870b0101040201030400ff5413` | `loop=00`, RGB=`#FF5413` |
| 23 | Color Wheel Right (3 o'clock) | `aa850b0101040201030400cb1eba` | `aa870b0101040201030400cb1eba` | `loop=00`, RGB=`#CB1EBA` |
| 24 | Color Wheel Bottom (6 o'clock) | `aa850b010104020103040032caff` | `aa870b010104020103040032caff` | `loop=00`, RGB=`#32CAFF` |
| 25 | Color Wheel Left (9 o'clock) | `aa850b0101040201030400f4f501` | `aa870b0101040201030400f4f501` | `loop=00`, RGB=`#F4F501` |
| 26 | Color Wheel Center (White) | `aa850b0101040201030400ffffff` | `aa870b0101040201030400ffffff` | `loop=00`, RGB=`#FFFFFF` |
| 27 | Color Loop ON | `aa850b0101040201030401ffffff` | `aa870b0101040201030401ffffff` | `loop=01`, RGB=`#FFFFFF` |

### D. Tempo (`CMD 0x8D` Tx / `CMD 0x8F` Rx)

| # | UI Action | Tx Hex (`h=0x0222`) | Rx Notification (`h=0x0212`) | Decoded Meaning |
|---|---|---|---|---|
| 32 | Tempo `0%` (Slow) | `aa8d0101` | `aa8f0101` | Tempo = `0x01` |
| 33 | Tempo `50%` (Medium) | `aa8d0102` | `aa8f0102` | Tempo = `0x02` |
| 34 | Tempo `100%` (Fast) | `aa8d0103` | `aa8f0103` | Tempo = `0x03` |

### E. Light Show Edit / CANVAS Patterns (`CMD 0x89`, `0x92`, `0x86`)

| # | UI Action | Tx Hex (`h=0x0222`) | Rx Notification (`h=0x0212`) | Decoded Meaning |
|---|---|---|---|---|
| 7 | Enter Edit Light Show | `aa890101` | `aa8803c10001` | Edit mode ON (`0x01`) |
| 14 | Exit Edit Light Show | `aa890100` | — | Edit mode OFF (`0x00`) |
| 8 | Preview `Nebula` | `aa9201c2c10000...` (454 bytes) | `aa8803c10000` | Preview CANVAS pattern `0x00` |
| 9 | Preview `Lullaby` | `aa9201c2c10001...` (454 bytes) | `aa8803c10001` | Preview CANVAS pattern `0x01` |
| 10 | Toggle `Nebula` OFF | `aa8601c3c1000000...` (455 bytes) | `aa870ac1040004000100020003` | Disable pattern `0x00` in CANVAS playlist |
| 11 | Toggle `Nebula` ON | `aa8601c3c1010000...` (455 bytes) | `aa870cc10500040001000200030000` | Enable pattern `0x00` in CANVAS playlist |

### F. Ambient Sound, Feedback Tone, & Device Info

| # | UI Action | Tx Hex (`h=0x0222`) | Rx Notification (`h=0x0212`) | Decoded Meaning |
|---|---|---|---|---|
| 39 | Ambient Sound ON | `aa850a0301030c0a0b0082f286` + `aa8d0101` | `aa870a03...` + `aa8f0101` | Dedicated light pattern (`0x03`, `#82F286`, tempo `0x01`) |
| 47 | Ambient Sound OFF | `aa850c0501050e110d0f1001f1fb04` | `aa870c05...` | Restores previous light show theme |
| 49 | Feedback Tone OFF | `aa670100` | — | Disable button sound effect (`0x00`) |
| 50 | Feedback Tone ON | `aa670101` | — | Enable button sound effect (`0x01`) |
| — | Battery / Status Query | `aa13020044` | `aa1203004464` | Battery level `0x64` = `100%` |

*(Note: Equalizer swipes `[35]–[38]` and Ambient Sound scene/duration taps `[40]–[46]` produced no BTATT packets; EQ was not engaged by the swipe gesture or requires a different gesture/endpoint.)*

---

## 4. Sub-Patterns & Playlist Protocol (`aa 85` / `aa 87`)

From the `0x0212` `aa 87` theme notifications in `btatt_packets.json`, each theme carries a list of active sub-pattern IDs:

```text
aa 85 <len> <theme_id> <active_flag> <count> <pattern_id_1 ... pattern_id_n> <color_loop> <R> <G> <B>
```

| Theme | Theme ID | Pattern Count | Decoded Sub-Pattern IDs | Known Names |
|---|---|---|---|---|
| **Nature** | `0x01` | 4 | `0x01, 0x02, 0x03, 0x04` | Pattern 1–4 |
| **Party** | `0x02` | 5 | `0x05, 0x06, 0x07, 0x08, 0x09` | Pattern 1–5 |
| **Spiritual** | `0x03` | 3 | `0x0a, 0x0b, 0x0c` | Pattern 1–3 |
| **Cocktail** | `0x04` | 4 | `0x13, 0x14, 0x15, 0x16` | Pattern 1–4 |
| **Weather** | `0x05` | 5 | `0x0d, 0x0e, 0x0f, 0x10, 0x11` | Sky, Cloud, Rain, Snow, Storm |
| **Canvas** | `0xc1` | 5 | `0x0000, 0x0001, 0x0002, 0x0003, 0x0004` | Nebula, Lullaby, Meadow, Marshmallow, Poetry |

---

## 5. Verified Sub-Pattern Select Command (`CMD 0x91` / `aa 91 02 <theme> <pattern>`)

Captured directly from `Edit Light show` in JBL Portable (`20:40:49 – 20:42:03`):
- **Tx (`h=0x0222`):** `aa 91 02 <theme_id> <pattern_id>` (for themes `0x01–0x05`)
- **Rx (`h=0x0212`):** `aa 88 02 <theme_id> <pattern_id>`
- **Canvas (`0xc1`):** Sends `aa 92 01 c2 c1 00 <pattern_id> <447-byte pixel data>` (454 bytes total); Rx `aa 88 03 c1 00 <pattern_id>`

| Theme | Theme ID | Real Sub-Pattern Name | Pattern ID | Tx Hex (`h=0x0222`) |
|---|---|---|---|---|
| **Nature** | `0x01` | Campfire | `0x01` | `aa91020101` |
| **Nature** | `0x01` | Aurora | `0x02` | `aa91020102` |
| **Nature** | `0x01` | Sea Wave | `0x03` | `aa91020103` |
| **Nature** | `0x01` | Universe | `0x04` | `aa91020104` |
| **Party** | `0x02` | Spin | `0x08` | `aa91020208` |
| **Party** | `0x02` | Rhythm | `0x06` | `aa91020206` |
| **Party** | `0x02` | Strobe | `0x05` | `aa91020205` |
| **Party** | `0x02` | Geometry | `0x07` | `aa91020207` |
| **Party** | `0x02` | Rainbow | `0x09` | `aa91020209` |
| **Spiritual** | `0x03` | Hover | `0x0b` | `aa9102030b` |
| **Spiritual** | `0x03` | Flow | `0x0a` | `aa9102030a` |
| **Spiritual** | `0x03` | Focus | `0x0c` | `aa9102030c` |
| **Cocktail** | `0x04` | Mojito | `0x14` | `aa91020414` |
| **Cocktail** | `0x04` | Fruit Gin | `0x13` | `aa91020413` |
| **Cocktail** | `0x04` | Tequila Sunrise | `0x15` | `aa91020415` |
| **Cocktail** | `0x04` | Cherry Margarita | `0x16` | `aa91020416` |
| **Weather** | `0x05` | Sky / Cloud / Rain / Snow / Storm | `0x11, 0x0d, 0x0e, 0x0f, 0x10` | `aa910205<id>` (`Rain`=`0x0e`) |
| **Canvas** | `0xc1` | Nebula | `0x00` | `aa9201c2c10000...` (454B) |
| **Canvas** | `0xc1` | Lullaby | `0x01` | `aa9201c2c10001...` (454B) |
| **Canvas** | `0xc1` | Meadow | `0x02` | `aa9201c2c10002...` (454B) |
| **Canvas** | `0xc1` | Marshmallow | `0x03` | `aa9201c2c10003...` (454B) |
| **Canvas** | `0xc1` | Poetry | `0x04` | `aa9201c2c10004...` (454B) |

## Rust port and support

These observations come from Bluetooth Classic ATT over BR/EDR. The BLE and
RFCOMM user-mode APIs on Windows are not equivalent transports. Linux and the
experimental macOS backend use Classic L2CAP; Windows has no direct backend.

The repository includes only the 447-byte RGB palettes needed for Nebula,
Lullaby and Marshmallow. Meadow and Poetry retain their original fallback
color and animation IDs; their actual palettes were not captured.
