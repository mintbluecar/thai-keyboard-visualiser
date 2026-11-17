//! macOS virtual key codes (`kVK_*`, HIToolbox Events.h) for each `Key`.
//! Plain data, compiled on every OS so it is tested everywhere.

use tkv_core::Key;

/// (key, kVK code). Values from HIToolbox Events.h (`kVK_ANSI_*` and the
/// layout-independent `kVK_*`), the same as `rust/tools/dump-mac-thai-layout.swift`.
const TABLE: [(Key, u16); 64] = {
    use Key::*;
    [
        (Backquote, 50), (Digit1, 18), (Digit2, 19), (Digit3, 20), (Digit4, 21), (Digit5, 23), (Digit6, 22),
        (Digit7, 26), (Digit8, 28), (Digit9, 25), (Digit0, 29), (Minus, 27), (Equal, 24),
        (Q, 12), (W, 13), (E, 14), (R, 15), (T, 17), (Y, 16), (U, 32), (I, 34), (O, 31), (P, 35),
        (BracketLeft, 33), (BracketRight, 30), (Backslash, 42),
        (A, 0), (S, 1), (D, 2), (F, 3), (G, 5), (H, 4), (J, 38), (K, 40), (L, 37), (Semicolon, 41), (Quote, 39),
        (Z, 6), (X, 7), (C, 8), (V, 9), (B, 11), (N, 45), (M, 46), (Comma, 43), (Period, 47), (Slash, 44),
        (Backspace, 51), (Tab, 48), (CapsLock, 57), (Enter, 36), (ShiftLeft, 56), (ShiftRight, 60),
        (ControlLeft, 59), (AltLeft, 58), (AltRight, 61), (MetaLeft, 55), (MetaRight, 54),
        (Space, 49), (Fn, 63), (ArrowLeft, 123), (ArrowUp, 126), (ArrowDown, 125), (ArrowRight, 124),
    ]
};

/// The macOS virtual key code for `key`.
pub fn mac_keycode(key: Key) -> Option<u16> {
    TABLE.iter().find(|(k, _)| *k == key).map(|(_, code)| *code)
}

/// The `Key` for a macOS virtual key code; `None` for keys the app doesn't draw.
pub fn key_from_mac_keycode(code: u16) -> Option<Key> {
    TABLE.iter().find(|(_, c)| *c == code).map(|(k, _)| *k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tkv_core::Geometry;

    const ALL: [Key; 64] = {
        use Key::*;
        [
            Backquote, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus, Equal,
            Q, W, E, R, T, Y, U, I, O, P, BracketLeft, BracketRight, Backslash,
            A, S, D, F, G, H, J, K, L, Semicolon, Quote,
            Z, X, C, V, B, N, M, Comma, Period, Slash,
            Backspace, Tab, CapsLock, Enter, ShiftLeft, ShiftRight, ControlLeft, AltLeft, AltRight, MetaLeft, MetaRight,
            Space, Fn, ArrowLeft, ArrowUp, ArrowDown, ArrowRight,
        ]
    };

    #[test]
    fn mac_keycodes_round_trip() {
        for key in ALL {
            if let Some(code) = mac_keycode(key) {
                assert_eq!(key_from_mac_keycode(code), Some(key), "{key:?} -> {code}");
            }
        }
    }

    #[test]
    fn mac_keycodes_cover_macbook_geometry() {
        for spec in Geometry::macbook_ansi().keys {
            if spec.key != Key::Fn {
                assert!(mac_keycode(spec.key).is_some(), "{:?} has no code", spec.key);
            }
        }
    }

    #[test]
    fn known_mac_keycodes() {
        assert_eq!(mac_keycode(Key::Q), Some(12));
        assert_eq!(mac_keycode(Key::A), Some(0));
        assert_eq!(mac_keycode(Key::Backquote), Some(50));
        assert_eq!(mac_keycode(Key::Space), Some(49));
        assert_eq!(mac_keycode(Key::ArrowLeft), Some(123));
        assert_eq!(key_from_mac_keycode(999), None);
    }
}
