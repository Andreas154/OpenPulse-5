# Canvas Studio: roadmap and hardware notes

**Status:** planned. The patterns below were direct Bluetooth experiments on a
JBL Pulse 5 paired with a Linux laptop. They are not features in the OpenPulse5
release. This page is the handoff for building them later.

## What I want to add

| Priority | Feature | First usable version |
| --- | --- | --- |
| 1 | **Draw on the speaker** | A small pixel editor with a color picker, brush, eraser, fill, undo, and a live preview on screen. Send to the speaker only on **Show on Pulse 5**. |
| 1 | **Symbols and letters** | Hand-drawn presets for a heart, crescent, lightning bolt, cross, arrow and bold Latin letters. Give each preset a foreground and background color instead of rasterizing phone emoji as-is. |
| 1 | **Position and color** | Default to the front above the JBL logo, with left/right offset, mirror, foreground/background colors and intensity. Keep the lower light off unless explicitly enabled. |
| 1 | **Still preview** | Send one frame and keep the connection open. Show a stop button and explain that the speaker might return to its regular effect on its own. |
| 2 | **Import and save locally** | Import a PNG, choose crop and placement, and reduce it to a few colors before sending. Save and reopen drawings locally; no upload or account needed. |
| 3 | **Simple animation** | Start with a fading heart, moon phases, or a comet around the shell. Let people change speed and stop it. Ship this only after checking whether frame updates restart or flicker on real hardware. |

## Tested on the physical speaker

- **Heart:** the final shape was recognizable in the owner's photos and live
  feedback. The successful version used a red silhouette and dark blue
  background. Earlier attempts with a black background and an uncalibrated
  offset looked like a red blob. The diffuser softens edges and mixes adjacent
  colors; large, simple shapes are a better fit than detailed emoji.
- **Calibration marks:** groups of nine consecutive entries produced distinct
  blue and green vertical regions when the speaker turned. That supports the
  nine-entry column model. It did not map every physical LED or establish the
  direction of every group.
- **Crescent:** a yellow crescent appeared without pulsing in the single-write
  test. The owner confirmed the second direction correction put it at the
  front. This is the best reference for logo alignment so far.
- **Letter N:** a white N frame was sent; legibility and left/right orientation
  were not visually confirmed. Don't count it as a tested font.
- **Thin white line:** a single column was visible but not centered or full
  height. The first attempt to add a matching ring pixel bent the top. A
  corrected, blended frame was sent, but its final appearance was not
  confirmed. Don't treat it as a verified straight line.
- **Duration:** a single write can look steady. Some previews reverted to a
  built-in effect. Sending frames every two seconds extended test windows but
  may have caused the visible pulse. Neither a permanent freeze nor an exact
  hold time has been established.

## Starting layout for the editor

Use a **14-column × 9-row** working grid for the side wall and model the top
and bottom as separate zones. These are **zero-based** indexes into the
149 consecutive RGB triplets, not indexes into the entire Bluetooth packet.

| Triplet indexes | Working interpretation | Evidence |
| --- | --- | --- |
| 0–8 | Nine lower/projection LEDs | Candidate ordering from the palette analysis. Not individually mapped. |
| 9–134 | 14 columns of nine side-wall LEDs | The repeating period of nine in three recorded palettes and the physical calibration marks support the model. |
| 135–148 | 14 LEDs on the upper ring | Candidate ordering. Adjacent colors align best with the side-wall top row if the ring runs in the reverse direction. Still needs a direct light-by-light check. |

For a draft coordinate system, set `row = 0` at the top and let `col` increase
in packet order. Use `side(col, row) = 9 + 9 * col + (8 - row)` and try
`upper(col) = 135 + (13 - col)`. Treat the second formula as a **hypothesis**,
not a device guarantee. Validate top/bottom and left/right with a numbered
or multicolor test before fixing the UI coordinates. Do not mix the nine
projection entries into the outer-wall grid.

The confirmed crescent was the following seven-by-seven mask. With `x = 0..6`
left to right and `y = 1..7` top to bottom, the sender used triplet index
`(13 - x) * 9 + (8 - y)` for each foreground cell. In the proposed side-wall
grid that corresponds to `col = 12 - x`. This reproduces the tested frame
without assuming a universal front offset for all units.

```
..####.
.###...
###....
###....
###....
.###...
..####.
```

The foreground was RGB `(178, 115, 5)`. The **test frame** set all other
entries 0–125 to `(0, 0, 29)` and 126–148 to black before inserting the
mask. That background is historical, not a recommended zone map. In the
editor, keep projection disabled by default and tune the front position
separately from the hue. Use an asymmetric mark to verify mirror direction
before drawing text. If a desired line falls between columns, static
brightness weighting across two neighbors can move its apparent center,
but the diffuser may make it look wider. Don't animate or blink them to
simulate a narrower line.

## How to send a still frame

Reuse the existing paired-device transport in [the Rust code](../src/transport.rs)
and keep the frame encoder with [the lighting protocol](../src/protocol.rs).
For the observed test on a paired Pulse 5:

1. Open the Classic Bluetooth L2CAP lighting channel (PSM `0x001f`) and
   subscribe: ATT `12 14 02 01 00`, then wait for `13`.
2. Select Canvas: send `52 22 02 | AA 90 01 C1`. The test scripts paused
   about 200 ms after this write; that's not a documented timing requirement.
3. Preview slot 0 with one write:
   `52 22 02 | AA 92 01 C2 C1 00 00 | 447 RGB bytes`.
   The 454-byte characteristic value is one packet, not several writes.
   `01 C2` is the big-endian body length: 3 selector bytes plus 447 color bytes.
4. Keep the connection open for the preview. For **Still**, do not resend
   the same frame on a timer. The write command has no ATT acknowledgement;
   a successful write is not proof of the displayed image.

Don't use the observed phone playlist operation `0x86` as a save API:
its behavior with custom palettes has not been verified. Store drawings on
the computer first. See the [full protocol notes](protocol.md) for wire
framing and state notifications.

## Where to resume

1. **Start offline.** Implement the editor preview and a pure Rust grid-to-RGB
   encoder. Test exact length, RGB order, the known crescent frame, and the
   separation of body, ring, and base. Preview without connecting.
2. **Confirm the physical map.** With the owner watching, test distinct
   columns, rows, and top-ring points one at a time. Use the JBL logo as
   angular zero. Record the observed wrap, mirror direction, and front
   offset. Don't include Bluetooth addresses or personal media in the repo.
3. **Ship a still preview first.** Give the user a clear stop action, don't
   interfere with sound playback, and stop queued frames on disconnect or
   reconnect. Check the heart and crescent by sight on the device.
4. **Only then test animation.** Measure how long a single frame lasts and
   whether changing frames resets a transition. Start slowly; a smooth
   built-in JBL effect does not establish a Bluetooth animation frame rate.
