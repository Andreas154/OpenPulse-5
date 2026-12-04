# How OpenPulse5 talks to the JBL Pulse 5

This is the part of the Pulse 5 lighting protocol that OpenPulse5 implements.
It was reconstructed from Android Bluetooth HCI recordings with JBL Portable
and Pulse 5 firmware **v0.7.5.7**, then checked against the Rust encoder and
decoder. It is not a JBL specification. Other firmware may behave differently.

## From the color picker to the speaker

The app takes three 8-bit values in **red, green, blue** order. The selected
light show determines how they are sent:

- **Nature, Party, Spiritual, Cocktail, Weather:** send the theme, its complete
  pattern list, the color-loop switch, and one RGB triplet.
- **Canvas:** send a complete 149-triplet pattern buffer. For a solid color,
  all 149 triplets are copies of the chosen RGB value. There is no loop byte in
  this Canvas message.

The Bluetooth worker handles the writes and reads separately from the GTK UI.
The color command goes to the speaker; it does not change the audio stream.

## Transport

Pair the speaker in the OS before opening OpenPulse5. The app uses **Classic
Bluetooth (BR/EDR) L2CAP**, PSM `0x001f`, carrying ATT. It does **not** use the
BLE fixed ATT channel. L2CAP channel IDs are allocated per connection and are
not part of the protocol constants. Linux uses a kernel L2CAP socket; the
experimental macOS backend uses IOBluetooth. The app uses known ATT handles
rather than discovering them again on each connection. In the capture, the
vendor service UUID was `65786365-6c70-6f69-6e74-2e636f6d0000`.

| Direction | ATT bytes (hex) | Purpose |
| --- | --- | --- |
| App → speaker | `12 14 02 01 00` | Write Request to descriptor `0x0214`: enable notifications with `0x0001`. |
| Speaker → app | `13` | Write Response. The app waits up to 3 seconds for it during setup, then sends a battery query. |
| App → speaker | `52 22 02 <value>` | Write Command to `0x0222`; one characteristic value per ATT packet. No ATT write response is expected. |
| Speaker → app | `1B 12 02 <value>` | Handle Value Notification from `0x0212`; the app decodes the value after the three-byte ATT prefix. |

ATT handles are little-endian on the wire. The longer Canvas **value** is
454 bytes; the corresponding ATT packet is 457 bytes, excluding L2CAP headers.
OpenPulse5 does not split that value into smaller writes. Notifications may
report state changes, but their presence or absence is not an ATT write receipt.

## Standard themes: one RGB value

A short characteristic value is `AA <command> <length> <body>`. The length
counts only the body, not the marker, command or length byte. For a color edit:

```text
AA 85 <7 + N> <theme> 01 <N> <N pattern IDs> <loop> <R> <G> <B>
```

The Rust encoder writes `01` in the field after the theme; its full meaning is
not known. The encoder uses the catalogue order below, which need not match
the order in a phone capture or a speaker notification. The next byte is the
number of pattern IDs, and the final four bytes are the loop switch (`00`
off, `01` on) and the raw RGB triplet.

Example: Nature, looping off, color **#00FF2A**, as the complete ATT write:

```text
52 22 02 | AA 85 0B | 01 01 04 | 01 02 03 04 | 00 | 00 FF 2A
   ATT      value     theme and    pattern IDs   loop     RGB
 header     header      count
```

Here `0B` is 11 = 7 + 4. To enable the color loop, change the **first** `00`
after the four pattern IDs to `01`; the second `00` is the red channel.
A theme notification (`87`) may return those fields with a different flag or
pattern order; OpenPulse5 validates the IDs and reads the final loop/RGB bytes.
A theme-only `87` notification is also accepted.

| Theme | Hex ID | Pattern order sent by OpenPulse5 |
| --- | --- | --- |
| Nature | `01` | `01` Campfire, `02` Aurora, `03` Sea Wave, `04` Universe |
| Party | `02` | `08` Spin, `06` Rhythm, `05` Strobe, `07` Geometry, `09` Rainbow |
| Spiritual | `03` | `0B` Hover, `0A` Flow, `0C` Focus |
| Cocktail | `04` | `14` Mojito, `13` Fruit Gin, `15` Tequila Sunrise, `16` Cherry Margarita |
| Weather | `05` | `11` Sky, `0D` Cloud, `0E` Rain, `0F` Snow, `10` Storm |

## Canvas: a full RGB buffer

```text
AA 92 01 C2 | C1 00 <slot> | <R G B> × 149
```

Unlike a short value, `92` uses the **two-byte big-endian** body length
`01 C2` = 450. The body contains a three-byte selector and 447 RGB bytes.
For example, Canvas slot `00` in solid **#0057FF** starts
`AA 92 01 C2 C1 00 00 00 57 FF` and repeats `00 57 FF` 148 more times.
The picker writes slot `00`; the separate solid-color command can target any
known slot. The mapping of those 149 positions to the physical LEDs is not
established.

Slots `00` Nebula, `01` Lullaby and `03` Marshmallow have recorded
[pattern data](../src/data/README.md). Slots `02` Meadow and `04` Poetry use
the original app's amber fallback (`FF 55 00` repeated), **not** their
factory palettes. A Canvas `87` notification reports `C1 <N> <00 slot> × N`
rather than RGB; `88 03 C1 00 <slot>` reports a selected Canvas pattern
(the leading `AA` is implicit in this last shorthand).

## Other values the app uses

All values below start with `AA` and travel in the same ATT envelopes.

| Operation | App sends | State notification decoded by the app |
| --- | --- | --- |
| Select theme | `AA 90 01 <theme>`, including Canvas `C1` | `AA 87 …` |
| Select a non-Canvas pattern | `AA 91 02 <theme> <pattern>` | `AA 88 02 <theme> <pattern>` |
| Brightness and light zones | `AA 8A 03 <brightness> <body> <bass-ring>`, brightness 20–80 decimal, zones 0/1 | `AA 8C 03` with the same fields |
| Tempo | `AA 8D 01 <speed>`, 1 slow, 2 medium, 3 fast | `AA 8F 01 <speed>` |
| Feedback tones | `AA 67 01 <on>` | No dedicated response handled |
| Battery percent | `AA 13 02 00 44` | `AA 12 03 00 44 <percent>` |

Brightness is `14`–`50` in hex (20–80 decimal, shown as 0–100% in the UI);
each zone flag is `00` off or `01` on. Tempo `01`, `02` and `03` means
slow, medium and fast. The battery byte is 0–100 decimal; `64` is 100%.
Ambient mode sends two separate values: `AA 85 0A 03 01 03 0C 0A 0B 00 82 F2 86`,
then `AA 8D 01 01`. Turning Ambient off in OpenPulse5 selects the last theme
with `90`; it does not replay the phone's entire previous light-show state.

The brightness slider maps its displayed 0–100% to the firmware's 20–80 range.
A displayed 0% is minimum brightness, not the same as turning both zones off.

## What is and is not verified

The older phone capture also contains edit control `89` and a Canvas playlist
write `86` with a two-byte length `01 C3` (451 body bytes). The current Rust
app does not emit either. The examples describe application values, not the
radio link's encryption or every firmware feature.

See [the Rust encoder and notification decoder](../src/protocol.rs) and
[the ATT transport](../src/transport.rs). Running `cargo test --locked protocol::tests`
checks the framing, RGB order, palettes and parser against fixed byte examples
without needing a speaker. Those tests are not physical Bluetooth tests.
