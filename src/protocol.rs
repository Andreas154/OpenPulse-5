//! JBL Pulse 5 characteristic values. No Bluetooth I/O, capture parser, or
//! device identifiers are needed at startup. The transport supplies ATT framing.

pub const BRIGHTNESS_MIN: u8 = 20;
pub const BRIGHTNESS_MAX: u8 = 80;
pub const CANVAS: u8 = 0xc1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    pub id: u8,
    /// UI order is significant: the original app uses this order for a color edit.
    pub patterns: &'static [(&'static str, u8)],
}

pub const THEMES: &[Theme] = &[
    Theme {
        name: "Nature",
        id: 1,
        patterns: &[
            ("Campfire", 1),
            ("Aurora", 2),
            ("Sea Wave", 3),
            ("Universe", 4),
        ],
    },
    Theme {
        name: "Party",
        id: 2,
        patterns: &[
            ("Spin", 8),
            ("Rhythm", 6),
            ("Strobe", 5),
            ("Geometry", 7),
            ("Rainbow", 9),
        ],
    },
    Theme {
        name: "Spiritual",
        id: 3,
        patterns: &[("Hover", 11), ("Flow", 10), ("Focus", 12)],
    },
    Theme {
        name: "Cocktail",
        id: 4,
        patterns: &[
            ("Mojito", 20),
            ("Fruit Gin", 19),
            ("Tequila Sunrise", 21),
            ("Cherry Margarita", 22),
        ],
    },
    Theme {
        name: "Weather",
        id: 5,
        patterns: &[
            ("Sky", 17),
            ("Cloud", 13),
            ("Rain", 14),
            ("Snow", 15),
            ("Storm", 16),
        ],
    },
    Theme {
        name: "Canvas",
        id: CANVAS,
        patterns: &[
            ("Nebula", 0),
            ("Lullaby", 1),
            ("Meadow", 2),
            ("Marshmallow", 3),
            ("Poetry", 4),
        ],
    },
];

fn lookup_theme(id: u8) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.id == id)
}

fn known_pattern(t: &Theme, id: u8) -> bool {
    t.patterns.iter().any(|&(_, p)| p == id)
}

const PIXELS: usize = 149;
const RGB_BYTES: usize = PIXELS * 3;

fn palette(pattern: u8) -> Option<&'static [u8; RGB_BYTES]> {
    match pattern {
        0 => Some(include_bytes!("data/nebula.rgb")),
        1 => Some(include_bytes!("data/lullaby.rgb")),
        3 => Some(include_bytes!("data/marshmallow.rgb")),
        _ => None,
    }
}

#[cfg(test)]
pub fn has_canvas_palette(pattern: u8) -> bool {
    palette(pattern).is_some()
}

fn canvas(pattern: u8, pixels: &[u8; RGB_BYTES]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(7 + RGB_BYTES);
    // 0x01c2 = 450 bytes after the two-byte length, including the 3-byte pattern selector.
    frame.extend_from_slice(&[0xaa, 0x92, 0x01, 0xc2, CANVAS, 0, pattern]);
    frame.extend_from_slice(pixels);
    frame
}

fn solid(pattern: u8, rgb: [u8; 3]) -> Vec<u8> {
    let mut pixels = [0; RGB_BYTES];
    for pixel in pixels.as_chunks_mut::<3>().0 {
        pixel.copy_from_slice(&rgb);
    }
    canvas(pattern, &pixels)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    QueryBattery,
    Theme(u8),
    Subpattern {
        theme: u8,
        pattern: u8,
    },
    RestoreWeather,
    CanvasSolid {
        pattern: u8,
        rgb: [u8; 3],
    },
    Color {
        theme: u8,
        rgb: [u8; 3],
        color_loop: bool,
    },
    Zones {
        brightness: u8,
        body: bool,
        bottom: bool,
    },
    Tempo(u8),
    /// On exit the caller supplies the last explicitly selected theme.
    Ambient {
        enabled: bool,
        restore_theme: u8,
    },
    FeedbackTone(bool),
}

impl Command {
    /// Ordered, complete characteristic writes. Do not concatenate or split.
    /// Sliders clamp to firmware limits; unknown theme/pattern IDs are rejected.
    pub fn frames(&self) -> Result<Vec<Vec<u8>>, &'static str> {
        let single = match *self {
            Self::QueryBattery => vec![0xaa, 0x13, 2, 0, 0x44],
            Self::Theme(id) => {
                lookup_theme(id).ok_or("Unknown theme")?;
                vec![0xaa, 0x90, 1, id]
            }
            Self::Subpattern { theme, pattern } => {
                let t = lookup_theme(theme).ok_or("Unknown theme")?;
                if !known_pattern(t, pattern) {
                    return Err("Pattern is not part of this theme");
                }
                if theme == CANVAS {
                    // Preserve the Python fallback for the two palettes not present in the capture.
                    palette(pattern)
                        .map_or_else(|| solid(pattern, [255, 85, 0]), |p| canvas(pattern, p))
                } else {
                    vec![0xaa, 0x91, 2, theme, pattern]
                }
            }
            Self::RestoreWeather => vec![
                0xaa, 0x85, 0x0c, 5, 1, 5, 0x0e, 0x11, 0x0d, 0x0f, 0x10, 1, 0xf1, 0xfb, 4,
            ],
            Self::CanvasSolid { pattern, rgb } => {
                if !lookup_theme(CANVAS).is_some_and(|t| known_pattern(t, pattern)) {
                    return Err("Unknown Canvas pattern");
                }
                solid(pattern, rgb)
            }
            Self::Color {
                theme: CANVAS, rgb, ..
            } => solid(0, rgb),
            Self::Color {
                theme,
                rgb,
                color_loop,
            } => {
                let t = lookup_theme(theme).ok_or("Unknown theme")?;
                let count = t.patterns.len() as u8; // Fixed catalogue of at most five patterns.
                let mut value = vec![0xaa, 0x85, 7 + count, theme, 1, count];
                value.extend(t.patterns.iter().map(|&(_, id)| id));
                value.push(color_loop.into());
                value.extend_from_slice(&rgb);
                value
            }
            Self::Zones {
                brightness,
                body,
                bottom,
            } => vec![
                0xaa,
                0x8a,
                3,
                brightness.clamp(BRIGHTNESS_MIN, BRIGHTNESS_MAX),
                body.into(),
                bottom.into(),
            ],
            Self::Tempo(speed) => vec![0xaa, 0x8d, 1, speed.clamp(1, 3)],
            Self::Ambient { enabled: true, .. } => {
                return Ok(vec![
                    vec![0xaa, 0x85, 0x0a, 3, 1, 3, 12, 10, 11, 0, 0x82, 0xf2, 0x86],
                    vec![0xaa, 0x8d, 1, 1],
                ]);
            }
            Self::Ambient {
                enabled: false,
                restore_theme,
            } => return Self::Theme(restore_theme).frames(),
            Self::FeedbackTone(enabled) => vec![0xaa, 0x67, 1, enabled.into()],
        };
        Ok(vec![single])
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notification {
    Battery(u8),
    Zones {
        brightness: u8,
        body: bool,
        bottom: bool,
    },
    Tempo(u8),
    Subpattern {
        theme: u8,
        pattern: u8,
    },
    Theme {
        theme: u8,
        color: Option<(bool, [u8; 3])>,
    },
}

/// Decode a notification value from the speaker's notify characteristic.
/// Unrelated device info, unknown firmware messages and malformed packets are ignored.
pub fn decode_notification(value: &[u8]) -> Option<Notification> {
    let [0xaa, kind, len, data @ ..] = value else {
        return None;
    };
    if usize::from(*len) != data.len() {
        return None;
    }
    match (kind, data) {
        (0x12, [0, 0x44, level @ 0..=100]) => Some(Notification::Battery(*level)),
        (0x8c, [brightness @ BRIGHTNESS_MIN..=BRIGHTNESS_MAX, body @ 0..=1, bottom @ 0..=1]) => {
            Some(Notification::Zones {
                brightness: *brightness,
                body: *body != 0,
                bottom: *bottom != 0,
            })
        }
        (0x8f, [speed @ 1..=3]) => Some(Notification::Tempo(*speed)),
        (0x88, [CANVAS, 0, pattern]) => pattern_notification(CANVAS, *pattern),
        (0x88, [theme, pattern]) if *theme != CANVAS => pattern_notification(*theme, *pattern),
        (0x87, [theme, rest @ ..]) => {
            let t = lookup_theme(*theme)?;
            let color = match rest {
                [] => None,
                [count, identifiers @ ..]
                    if *theme == CANVAS && identifiers.len() == usize::from(*count) * 2 =>
                {
                    if !identifiers
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .all(|p| p[0] == 0 && known_pattern(t, p[1]))
                    {
                        return None;
                    }
                    None
                }
                [_, count, tail @ ..]
                    if *theme != CANVAS && tail.len() == usize::from(*count) + 4 =>
                {
                    let (ids, color) = tail.split_at(usize::from(*count));
                    if !ids.iter().all(|&id| known_pattern(t, id)) || color[0] > 1 {
                        return None;
                    }
                    Some((color[0] != 0, [color[1], color[2], color[3]]))
                }
                _ => return None,
            };
            Some(Notification::Theme {
                theme: *theme,
                color,
            })
        }
        _ => None,
    }
}

fn pattern_notification(theme: u8, pattern: u8) -> Option<Notification> {
    known_pattern(lookup_theme(theme)?, pattern)
        .then_some(Notification::Subpattern { theme, pattern })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn one(command: Command) -> Vec<u8> {
        let values = command.frames().unwrap();
        assert_eq!(values.len(), 1);
        values.into_iter().next().unwrap()
    }

    #[test]
    fn golden_values_for_single_writes() {
        assert_eq!(one(Command::QueryBattery), [0xaa, 0x13, 2, 0, 0x44]);
        assert_eq!(one(Command::FeedbackTone(false)), [0xaa, 0x67, 1, 0]);
        assert_eq!(one(Command::FeedbackTone(true)), [0xaa, 0x67, 1, 1]);
        assert_eq!(
            one(Command::RestoreWeather),
            [0xaa, 0x85, 0x0c, 5, 1, 5, 14, 17, 13, 15, 16, 1, 241, 251, 4]
        );
    }

    #[test]
    fn documented_slider_ranges() {
        for (requested, sent) in [(0, 20), (20, 20), (50, 50), (80, 80), (255, 80)] {
            for body in [false, true] {
                for bottom in [false, true] {
                    assert_eq!(
                        one(Command::Zones {
                            brightness: requested,
                            body,
                            bottom
                        }),
                        [0xaa, 0x8a, 3, sent, u8::from(body), u8::from(bottom)]
                    );
                }
            }
        }
        for (requested, sent) in [(0, 1), (1, 1), (2, 2), (3, 3), (255, 3)] {
            assert_eq!(one(Command::Tempo(requested)), [0xaa, 0x8d, 1, sent]);
        }
    }

    #[test]
    fn every_pattern_is_in_the_correct_theme() {
        let mut verified = 0;
        for t in THEMES {
            assert_eq!(one(Command::Theme(t.id)), [0xaa, 0x90, 1, t.id]);
            for &(_, pattern) in t.patterns {
                let value = one(Command::Subpattern {
                    theme: t.id,
                    pattern,
                });
                if t.id != CANVAS {
                    assert_eq!(value, [0xaa, 0x91, 2, t.id, pattern]);
                    assert_eq!(
                        decode_notification(&[0xaa, 0x88, 2, t.id, pattern]),
                        Some(Notification::Subpattern {
                            theme: t.id,
                            pattern
                        })
                    );
                } else {
                    assert_eq!(&value[..7], [0xaa, 0x92, 1, 0xc2, CANVAS, 0, pattern]);
                    assert_eq!(value.len(), 454);
                    assert_eq!(
                        decode_notification(&[0xaa, 0x88, 3, CANVAS, 0, pattern]),
                        Some(Notification::Subpattern {
                            theme: CANVAS,
                            pattern
                        })
                    );
                }
                verified += 1;
            }
        }
        assert_eq!(verified, 26);
        assert!(Command::Theme(0xff).frames().is_err());
        assert!(Command::Subpattern {
            theme: 1,
            pattern: 8
        }
        .frames()
        .is_err());
        assert!(Command::Color {
            theme: 0,
            rgb: [0; 3],
            color_loop: false
        }
        .frames()
        .is_err());
        assert!(Command::CanvasSolid {
            pattern: 5,
            rgb: [0; 3]
        }
        .frames()
        .is_err());
    }

    #[test]
    fn palette_bytes_match_source_and_missing_palettes_use_the_original_fallback() {
        // Independent FNV-1a fingerprints of just the 149 RGB triplets from the public sample.
        for (pattern, hash) in [(0, 0xfc50201cu32), (1, 0x263d4144), (3, 0xbdb23c78)] {
            let frame = one(Command::Subpattern {
                theme: CANVAS,
                pattern,
            });
            assert!(has_canvas_palette(pattern));
            assert_eq!(
                frame[7..]
                    .iter()
                    .fold(0x811c9dc5u32, |h, &b| (h ^ u32::from(b))
                        .wrapping_mul(0x01000193)),
                hash
            );
        }
        for pattern in [2, 4] {
            assert!(!has_canvas_palette(pattern));
            let frame = one(Command::Subpattern {
                theme: CANVAS,
                pattern,
            });
            assert_eq!(frame[7..], [255, 85, 0].repeat(149));
        }
    }

    #[test]
    fn canvas_custom_color_is_full_rgb_and_loop_does_not_change_it() {
        let rgb = [18, 87, 255];
        let value = one(Command::CanvasSolid { pattern: 4, rgb });
        assert_eq!(value.len(), 454);
        assert_eq!(&value[..7], [0xaa, 0x92, 1, 0xc2, CANVAS, 0, 4]);
        assert_eq!(value[7..], rgb.repeat(149));
        for color_loop in [false, true] {
            assert_eq!(
                one(Command::Color {
                    theme: CANVAS,
                    rgb,
                    color_loop
                }),
                one(Command::CanvasSolid { pattern: 0, rgb })
            );
        }
    }

    #[test]
    fn color_edits_preserve_complete_playlists_and_byte_order() {
        for (theme, ids) in [
            (1, &[1, 2, 3, 4][..]),
            (2, &[8, 6, 5, 7, 9]),
            (3, &[11, 10, 12]),
            (4, &[20, 19, 21, 22]),
            (5, &[17, 13, 14, 15, 16]),
        ] {
            for color_loop in [false, true] {
                let rgb = [0, 255, 42];
                let mut value = one(Command::Color {
                    theme,
                    rgb,
                    color_loop,
                });
                assert_eq!(
                    &value[..6],
                    [0xaa, 0x85, 7 + ids.len() as u8, theme, 1, ids.len() as u8]
                );
                assert_eq!(&value[6..6 + ids.len()], ids);
                assert_eq!(&value[6 + ids.len()..], [u8::from(color_loop), 0, 255, 42]);
                // A theme update carries the same body as a color write.
                value[1] = 0x87;
                assert_eq!(
                    decode_notification(&value),
                    Some(Notification::Theme {
                        theme,
                        color: Some((color_loop, rgb))
                    })
                );
            }
        }
    }

    #[test]
    fn ambient_writes_are_separate_and_exit_restores_requested_theme() {
        assert_eq!(
            Command::Ambient {
                enabled: true,
                restore_theme: 5
            }
            .frames()
            .unwrap(),
            [
                vec![0xaa, 0x85, 0x0a, 3, 1, 3, 12, 10, 11, 0, 130, 242, 134],
                vec![0xaa, 0x8d, 1, 1]
            ]
        );
        for t in THEMES {
            assert_eq!(
                one(Command::Ambient {
                    enabled: false,
                    restore_theme: t.id
                }),
                one(Command::Theme(t.id))
            );
        }
    }

    #[test]
    fn decodes_captured_notifications_without_confusing_canvas_ids_with_color() {
        assert_eq!(
            decode_notification(&[0xaa, 0x12, 3, 0, 0x44, 100]),
            Some(Notification::Battery(100))
        );
        assert_eq!(
            decode_notification(&[0xaa, 0x8c, 3, 80, 0, 1]),
            Some(Notification::Zones {
                brightness: 80,
                body: false,
                bottom: true
            })
        );
        assert_eq!(
            decode_notification(&[0xaa, 0x8f, 1, 2]),
            Some(Notification::Tempo(2))
        );
        assert_eq!(
            decode_notification(&[0xaa, 0x87, 10, CANVAS, 4, 0, 4, 0, 1, 0, 2, 0, 3]),
            Some(Notification::Theme {
                theme: CANVAS,
                color: None
            })
        );
        assert_eq!(
            decode_notification(&[0xaa, 0x87, 11, 4, 2, 4, 20, 19, 22, 21, 1, 0, 203, 255]),
            Some(Notification::Theme {
                theme: 4,
                color: Some((true, [0, 203, 255]))
            })
        );
    }

    #[test]
    fn invalid_notifications_never_update_state() {
        let bad: &[&[u8]] = &[
            &[],
            &[0xaa],
            &[0xaa, 0x12],
            &[0xff, 0x8f, 1, 1],
            &[0xaa, 0x12, 3, 0, 0x44],
            &[0xaa, 0x12, 3, 0, 0x44, 100, 1],
            &[0xaa, 0x12, 3, 0, 0x44, 101],
            &[0xaa, 0x12, 3, 0, 0x43, 50],
            &[0xaa, 0x8f, 1, 0],
            &[0xaa, 0x8c, 3, 255, 1, 0],
            &[0xaa, 0x8c, 3, 50, 2, 0],
            &[0xaa, 0x88, 2, CANVAS, 0],
            &[0xaa, 0x88, 3, CANVAS, 1, 3],
            &[0xaa, 0x88, 2, 3, 22],
            &[0xaa, 0x87, 4, CANVAS, 2, 0, 1],
            &[0xaa, 0x87, 4, CANVAS, 1, 0, 0xff],
            &[0xaa, 0x87, 6, 1, 1, 4, 1, 2, 3],
            &[0xaa, 0x87, 7, 1, 1, 0, 2, 127, 0, 0],
        ];
        for &v in bad {
            assert_eq!(decode_notification(v), None, "{v:02x?}");
        }
        let good = [0xaa, 0x87, 11, 1, 1, 4, 2, 1, 4, 3, 0, 109, 241, 158];
        for i in 0..good.len() {
            assert_eq!(decode_notification(&good[..i]), None);
        }
    }
}
