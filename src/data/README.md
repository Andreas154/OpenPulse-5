# Canvas palettes

Each `.rgb` file contains exactly 149 RGB triplets (447 bytes), no headers
or metadata. They are built into the Rust executable, not opened at runtime.

The source is the project's original protocol sample at commit `aa36840`
(`captures/btatt_packets.json`). Use only outbound write-command values
(opcode `52`, attribute `0222`) of exactly 454 bytes beginning
`aa 92 01 c2 c1 00`. Byte 6 is the pattern ID; bytes 7–453, inclusive,
are the palette. As in the original app, the last qualifying value wins.

| File | Pattern ID |
| --- | --- |
| nebula.rgb | 0 |
| lullaby.rgb | 1 |
| marshmallow.rgb | 3 |

The checked-in sample contains no palette values for Meadow (2) or Poetry
(4). The controller preserves the original app's amber fallback for those
two IDs. It does not claim that amber is their factory palette.
