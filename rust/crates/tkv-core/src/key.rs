use serde::{Deserialize, Serialize};

/// A physical key, independent of operating system and layout. The platform
/// layer maps its own key codes (macOS `kVK_*`, Windows scan codes) to these.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Key {
    Backquote, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0, Minus, Equal,
    Q, W, E, R, T, Y, U, I, O, P, BracketLeft, BracketRight, Backslash,
    A, S, D, F, G, H, J, K, L, Semicolon, Quote,
    Z, X, C, V, B, N, M, Comma, Period, Slash,
    Backspace, Tab, CapsLock, Enter, ShiftLeft, ShiftRight, ControlLeft, AltLeft, AltRight, MetaLeft, MetaRight,
    Space, Fn, ArrowLeft, ArrowUp, ArrowDown, ArrowRight,
}

impl Key {
    /// The legend printed on a US keyboard for a character key (uppercase
    /// letters, plain symbols): the blue corner letter. `None` for keys
    /// whose label doesn't come from the layout.
    pub fn us_legend(self) -> Option<&'static str> {
        use Key::*;
        Some(match self {
            Backquote => "`", Digit1 => "1", Digit2 => "2", Digit3 => "3", Digit4 => "4", Digit5 => "5",
            Digit6 => "6", Digit7 => "7", Digit8 => "8", Digit9 => "9", Digit0 => "0", Minus => "-", Equal => "=",
            Q => "Q", W => "W", E => "E", R => "R", T => "T", Y => "Y", U => "U", I => "I", O => "O", P => "P",
            BracketLeft => "[", BracketRight => "]", Backslash => "\\",
            A => "A", S => "S", D => "D", F => "F", G => "G", H => "H", J => "J", K => "K", L => "L",
            Semicolon => ";", Quote => "'",
            Z => "Z", X => "X", C => "C", V => "V", B => "B", N => "N", M => "M",
            Comma => ",", Period => ".", Slash => "/",
            _ => return None,
        })
    }
}
