use crate::key::Key;

/// A rectangle in key units: 1.0 is one standard key, y grows downward,
/// and the gaps between keys are not included.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct UnitRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// What a key is for drawing: a character key (label from the live layout)
/// or a key with a fixed, small grey label.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KeyKind {
    Character,
    Modifier(&'static str),
}

/// One key's position and identity on the drawn keyboard.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct KeySpec {
    pub key: Key,
    pub rect: UnitRect,
    pub kind: KeyKind,
}

/// A keyboard to draw: every key, and the overall size in key units.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub keys: Vec<KeySpec>,
    pub unit_width: f32,
    pub unit_height: f32,
}

impl Geometry {
    /// The MacBook ANSI keyboard (no function row), as the Swift app draws it.
    pub fn macbook_ansi() -> Geometry {
        use Key::*;
        let mut keys = character_row(&[Backquote, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
            Digit9, Digit0, Minus, Equal], 0.0, 0.0);
        keys.push(modifier(Backspace, 13.0, 0.0, 1.5, 1.0, "delete"));

        keys.push(modifier(Tab, 0.0, 1.0, 1.5, 1.0, "tab"));
        keys.extend(character_row(&[Q, W, E, R, T, Y, U, I, O, P, BracketLeft, BracketRight, Backslash], 1.0, 1.5));

        keys.push(modifier(CapsLock, 0.0, 2.0, 1.75, 1.0, "caps"));
        keys.extend(character_row(&[A, S, D, F, G, H, J, K, L, Semicolon, Quote], 2.0, 1.75));
        keys.push(modifier(Enter, 12.75, 2.0, 1.75, 1.0, "return"));

        keys.push(modifier(ShiftLeft, 0.0, 3.0, 2.25, 1.0, "shift"));
        keys.extend(character_row(&[Z, X, C, V, B, N, M, Comma, Period, Slash], 3.0, 2.25));
        keys.push(modifier(ShiftRight, 12.25, 3.0, 2.25, 1.0, "shift"));

        keys.extend([
            modifier(Fn, 0.0, 4.0, 1.0, 1.0, "fn"),
            modifier(ControlLeft, 1.0, 4.0, 1.0, 1.0, "control"),
            modifier(AltLeft, 2.0, 4.0, 1.0, 1.0, "option"),
            modifier(MetaLeft, 3.0, 4.0, 1.25, 1.0, "command"),
            modifier(Space, 4.25, 4.0, 5.0, 1.0, ""),
            modifier(MetaRight, 9.25, 4.0, 1.25, 1.0, "command"),
            modifier(AltRight, 10.5, 4.0, 1.0, 1.0, "option"),
            modifier(ArrowLeft, 11.5, 4.0, 1.0, 1.0, "◀"),
            modifier(ArrowUp, 12.5, 4.0, 1.0, 0.5, "▲"),
            modifier(ArrowDown, 12.5, 4.5, 1.0, 0.5, "▼"),
            modifier(ArrowRight, 13.5, 4.0, 1.0, 1.0, "▶"),
        ]);
        Geometry { keys, unit_width: 14.5, unit_height: 5.0 }
    }

    /// The main block of a US (ANSI) 75% keyboard plus its arrow keys: no
    /// function row, no navigation column. The arrows are a MacBook-style
    /// cluster after Fn (half-height ↑ ↓) and the right Shift runs to the
    /// edge, so the block is a full rectangle.
    pub fn pc75_main_block() -> Geometry {
        use Key::*;
        let mut keys = character_row(&[Backquote, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
            Digit9, Digit0, Minus, Equal], 0.0, 0.0);
        keys.push(modifier(Backspace, 13.0, 0.0, 2.0, 1.0, "Backspace"));

        keys.push(modifier(Tab, 0.0, 1.0, 1.5, 1.0, "Tab"));
        keys.extend(character_row(&[Q, W, E, R, T, Y, U, I, O, P, BracketLeft, BracketRight], 1.0, 1.5));
        keys.push(KeySpec { key: Backslash, rect: UnitRect { x: 13.5, y: 1.0, w: 1.5, h: 1.0 }, kind: KeyKind::Character });

        keys.push(modifier(CapsLock, 0.0, 2.0, 1.75, 1.0, "Caps Lock"));
        keys.extend(character_row(&[A, S, D, F, G, H, J, K, L, Semicolon, Quote], 2.0, 1.75));
        keys.push(modifier(Enter, 12.75, 2.0, 2.25, 1.0, "Enter"));

        keys.push(modifier(ShiftLeft, 0.0, 3.0, 2.25, 1.0, "Shift"));
        keys.extend(character_row(&[Z, X, C, V, B, N, M, Comma, Period, Slash], 3.0, 2.25));
        keys.push(modifier(ShiftRight, 12.25, 3.0, 2.75, 1.0, "Shift"));

        keys.extend([
            modifier(ControlLeft, 0.0, 4.0, 1.25, 1.0, "Control"),
            modifier(MetaLeft, 1.25, 4.0, 1.25, 1.0, "Windows"),
            modifier(AltLeft, 2.5, 4.0, 1.25, 1.0, "Alt"),
            modifier(Space, 3.75, 4.0, 6.25, 1.0, ""),
            modifier(AltRight, 10.0, 4.0, 1.0, 1.0, "Alt"),
            modifier(Fn, 11.0, 4.0, 1.0, 1.0, "Fn"),
            modifier(ArrowLeft, 12.0, 4.0, 1.0, 1.0, "◀"),
            modifier(ArrowUp, 13.0, 4.0, 1.0, 0.5, "▲"),
            modifier(ArrowDown, 13.0, 4.5, 1.0, 0.5, "▼"),
            modifier(ArrowRight, 14.0, 4.0, 1.0, 1.0, "▶"),
        ]);
        Geometry { keys, unit_width: 15.0, unit_height: 5.0 }
    }

    /// Every character key, in drawing order.
    pub fn character_keys(&self) -> Vec<Key> {
        self.keys.iter().filter(|k| k.kind == KeyKind::Character).map(|k| k.key).collect()
    }
}

/// 1×1 character keys, one per key, left to right from `start_x`.
fn character_row(keys: &[Key], y: f32, start_x: f32) -> Vec<KeySpec> {
    keys.iter()
        .enumerate()
        .map(|(i, &key)| KeySpec {
            key,
            rect: UnitRect { x: start_x + i as f32, y, w: 1.0, h: 1.0 },
            kind: KeyKind::Character,
        })
        .collect()
}

fn modifier(key: Key, x: f32, y: f32, w: f32, h: f32, label: &'static str) -> KeySpec {
    KeySpec { key, rect: UnitRect { x, y, w, h }, kind: KeyKind::Modifier(label) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both() -> [Geometry; 2] {
        [Geometry::macbook_ansi(), Geometry::pc75_main_block()]
    }

    fn spec(g: &Geometry, key: Key) -> KeySpec {
        *g.keys.iter().find(|k| k.key == key).unwrap_or_else(|| panic!("{key:?} missing"))
    }

    fn row_right_edge(g: &Geometry, row: f32) -> f32 {
        g.keys.iter().filter(|k| k.rect.y.floor() == row).map(|k| k.rect.x + k.rect.w).fold(0.0, f32::max)
    }

    #[test]
    fn has_47_character_keys() {
        for g in both() {
            assert_eq!(g.character_keys().len(), 47);
        }
    }

    #[test]
    fn character_keys_unique() {
        for g in both() {
            let mut keys = g.character_keys();
            keys.sort();
            keys.dedup();
            assert_eq!(keys.len(), 47);
        }
    }

    #[test]
    fn no_keys_overlap() {
        for g in both() {
            for (i, a) in g.keys.iter().enumerate() {
                for b in &g.keys[i + 1..] {
                    let w = (a.rect.x + a.rect.w).min(b.rect.x + b.rect.w) - a.rect.x.max(b.rect.x);
                    let h = (a.rect.y + a.rect.h).min(b.rect.y + b.rect.h) - a.rect.y.max(b.rect.y);
                    assert!(w <= 1e-4 || h <= 1e-4, "{:?} overlaps {:?}", a.key, b.key);
                }
            }
        }
    }

    #[test]
    fn both_shift_keys_present() {
        for g in both() {
            assert_eq!(spec(&g, Key::ShiftLeft).kind, spec(&g, Key::ShiftRight).kind);
        }
    }

    #[test]
    fn macbook_rows_are_14_5_wide() {
        let g = Geometry::macbook_ansi();
        for row in 0..5 {
            assert_eq!(row_right_edge(&g, row as f32), 14.5, "row {row}");
        }
    }

    #[test]
    fn macbook_unit_size_is_14_5_by_5() {
        let g = Geometry::macbook_ansi();
        assert_eq!((g.unit_width, g.unit_height), (14.5, 5.0));
    }

    #[test]
    fn macbook_matches_swift() {
        let g = Geometry::macbook_ansi();
        assert_eq!(spec(&g, Key::Tab).rect.w, 1.5);
        assert_eq!(spec(&g, Key::CapsLock).rect.w, 1.75);
        assert_eq!((spec(&g, Key::Enter).rect.x, spec(&g, Key::Enter).rect.w), (12.75, 1.75));
        assert_eq!(spec(&g, Key::ShiftLeft).rect.w, 2.25);
        assert_eq!((spec(&g, Key::ShiftRight).rect.x, spec(&g, Key::ShiftRight).rect.w), (12.25, 2.25));
        assert_eq!((spec(&g, Key::ArrowUp).rect.y, spec(&g, Key::ArrowUp).rect.h), (4.0, 0.5));
        assert_eq!(spec(&g, Key::ArrowDown).rect.y, 4.5);
        assert_eq!((spec(&g, Key::Space).rect.x, spec(&g, Key::Space).rect.w), (4.25, 5.0));
        assert_eq!(spec(&g, Key::Enter).kind, KeyKind::Modifier("return"));
        assert_eq!(spec(&g, Key::MetaLeft).kind, KeyKind::Modifier("command"));
        assert_eq!(spec(&g, Key::AltRight).kind, KeyKind::Modifier("option"));
    }

    #[test]
    fn pc75_row_widths() {
        let g = Geometry::pc75_main_block();
        assert_eq!(row_right_edge(&g, 0.0), 15.0);
        assert_eq!(row_right_edge(&g, 1.0), 15.0);
        assert_eq!(row_right_edge(&g, 2.0), 15.0);
        assert_eq!(row_right_edge(&g, 3.0), 15.0);
        assert_eq!(row_right_edge(&g, 4.0), 15.0);
    }

    #[test]
    fn pc75_unit_size_is_15_by_5() {
        let g = Geometry::pc75_main_block();
        assert_eq!((g.unit_width, g.unit_height), (15.0, 5.0));
    }

    #[test]
    fn pc75_widths() {
        let g = Geometry::pc75_main_block();
        let expected = [
            (Key::Backspace, 2.0), (Key::Tab, 1.5), (Key::Backslash, 1.5), (Key::CapsLock, 1.75),
            (Key::Enter, 2.25), (Key::ShiftLeft, 2.25), (Key::ShiftRight, 2.75), (Key::ControlLeft, 1.25),
            (Key::MetaLeft, 1.25), (Key::AltLeft, 1.25), (Key::Space, 6.25), (Key::AltRight, 1.0), (Key::Fn, 1.0),
        ];
        for (key, w) in expected {
            assert_eq!(spec(&g, key).rect.w, w, "{key:?}");
        }
    }

    #[test]
    fn pc75_arrows_are_a_mac_style_cluster_in_the_bottom_row() {
        let g = Geometry::pc75_main_block();
        let expected = [
            (Key::ArrowLeft, 12.0, 4.0, 1.0, "◀"), (Key::ArrowUp, 13.0, 4.0, 0.5, "▲"),
            (Key::ArrowDown, 13.0, 4.5, 0.5, "▼"), (Key::ArrowRight, 14.0, 4.0, 1.0, "▶"),
        ];
        for (key, x, y, h, label) in expected {
            let s = spec(&g, key);
            assert_eq!((s.rect.x, s.rect.y, s.rect.w, s.rect.h), (x, y, 1.0, h), "{key:?}");
            assert_eq!(s.kind, KeyKind::Modifier(label), "{key:?}");
        }
        assert!(g.keys.iter().all(|k| k.key != Key::MetaRight), "no right Windows key on this board");
    }

    #[test]
    fn pc75_labels() {
        let g = Geometry::pc75_main_block();
        let expected = [
            (Key::Backspace, "Backspace"), (Key::Tab, "Tab"), (Key::CapsLock, "Caps Lock"), (Key::Enter, "Enter"),
            (Key::ShiftLeft, "Shift"), (Key::ShiftRight, "Shift"), (Key::ControlLeft, "Control"),
            (Key::MetaLeft, "Windows"), (Key::AltLeft, "Alt"), (Key::AltRight, "Alt"), (Key::Fn, "Fn"), (Key::Space, ""),
        ];
        for (key, label) in expected {
            assert_eq!(spec(&g, key).kind, KeyKind::Modifier(label), "{key:?}");
        }
    }

    #[test]
    fn every_character_key_has_a_us_legend() {
        for g in both() {
            for key in g.character_keys() {
                assert!(key.us_legend().is_some(), "{key:?}");
            }
        }
        assert_eq!(Key::Q.us_legend(), Some("Q"));
        assert_eq!(Key::Backslash.us_legend(), Some("\\"));
        assert_eq!(Key::Space.us_legend(), None);
    }
}
