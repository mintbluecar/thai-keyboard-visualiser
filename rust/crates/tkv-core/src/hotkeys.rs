use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::key::Key;

/// An action a global hotkey triggers: snap the keyboard to an edge or
/// corner of the screen, or resize it.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HotkeyAction {
    SnapTop,
    SnapBottom,
    SnapLeft,
    SnapRight,
    SnapTopLeft,
    SnapTopRight,
    SnapBottomLeft,
    SnapBottomRight,
    Bigger,
    Smaller,
}

impl HotkeyAction {
    pub const ALL: [HotkeyAction; 10] = [
        HotkeyAction::SnapTop, HotkeyAction::SnapBottom, HotkeyAction::SnapLeft, HotkeyAction::SnapRight,
        HotkeyAction::SnapTopLeft, HotkeyAction::SnapTopRight, HotkeyAction::SnapBottomLeft,
        HotkeyAction::SnapBottomRight, HotkeyAction::Bigger, HotkeyAction::Smaller,
    ];

    /// The name shown in Settings and in the compatibility check.
    pub fn title(self) -> &'static str {
        match self {
            HotkeyAction::SnapTop => "Snap to top",
            HotkeyAction::SnapBottom => "Snap to bottom",
            HotkeyAction::SnapLeft => "Snap to left",
            HotkeyAction::SnapRight => "Snap to right",
            HotkeyAction::SnapTopLeft => "Snap to top-left",
            HotkeyAction::SnapTopRight => "Snap to top-right",
            HotkeyAction::SnapBottomLeft => "Snap to bottom-left",
            HotkeyAction::SnapBottomRight => "Snap to bottom-right",
            HotkeyAction::Bigger => "Bigger",
            HotkeyAction::Smaller => "Smaller",
        }
    }
}

/// Modifier keys of a hotkey. `alt` is Option on the Mac; `meta` is
/// Command on the Mac and the Windows key on Windows.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// A key plus modifiers identifying a global hotkey.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub key: Key,
    pub modifiers: Modifiers,
}

/// How a hotkey's modifiers are written: Mac symbols or Windows words.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ModifierStyle {
    Mac,
    Windows,
}

impl HotkeyBinding {
    /// The binding as shown in Settings: "⌃⌥←" on the Mac (modifier order
    /// as Swift's `HotkeyDisplay`: ⌃⌥⇧⌘), "Ctrl+Alt+←" on Windows.
    pub fn display(&self, style: ModifierStyle) -> String {
        let m = self.modifiers;
        let key = key_name(self.key);
        match style {
            ModifierStyle::Mac => {
                let symbols = [(m.ctrl, "⌃"), (m.alt, "⌥"), (m.shift, "⇧"), (m.meta, "⌘")];
                let mut s: String = symbols.iter().filter(|(on, _)| *on).map(|(_, sym)| *sym).collect();
                s.push_str(&key);
                s
            }
            ModifierStyle::Windows => {
                let words = [(m.ctrl, "Ctrl"), (m.alt, "Alt"), (m.shift, "Shift"), (m.meta, "Win")];
                let mut parts: Vec<String> = words.iter().filter(|(on, _)| *on).map(|(_, w)| w.to_string()).collect();
                parts.push(key);
                parts.join("+")
            }
        }
    }
}

/// A key's name in a hotkey, as Swift's `HotkeyDisplay.names`.
fn key_name(key: Key) -> String {
    match key {
        Key::ArrowLeft => "←".into(),
        Key::ArrowRight => "→".into(),
        Key::ArrowUp => "↑".into(),
        Key::ArrowDown => "↓".into(),
        Key::Space => "Space".into(),
        Key::Enter => "Return".into(),
        Key::Tab => "Tab".into(),
        Key::Backspace => "Delete".into(),
        Key::Minus => "\u{2212}".into(),
        other => other.us_legend().map(str::to_string).unwrap_or_else(|| format!("{other:?}")),
    }
}

/// The default hotkeys: Ctrl+Option (Mac) / Ctrl+Alt (Windows) plus an arrow
/// snaps to that edge's centre, U/I/J/K snap to a corner, =/− resize.
pub fn default_hotkeys() -> BTreeMap<HotkeyAction, HotkeyBinding> {
    let modifiers = Modifiers { ctrl: true, alt: true, ..Default::default() };
    [
        (HotkeyAction::SnapTop, Key::ArrowUp),
        (HotkeyAction::SnapBottom, Key::ArrowDown),
        (HotkeyAction::SnapLeft, Key::ArrowLeft),
        (HotkeyAction::SnapRight, Key::ArrowRight),
        (HotkeyAction::SnapTopLeft, Key::U),
        (HotkeyAction::SnapTopRight, Key::I),
        (HotkeyAction::SnapBottomLeft, Key::J),
        (HotkeyAction::SnapBottomRight, Key::K),
        (HotkeyAction::Bigger, Key::Equal),
        (HotkeyAction::Smaller, Key::Minus),
    ]
    .into_iter()
    .map(|(action, key)| (action, HotkeyBinding { key, modifiers }))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(key: Key, ctrl: bool, alt: bool, shift: bool, meta: bool) -> HotkeyBinding {
        HotkeyBinding { key, modifiers: Modifiers { ctrl, alt, shift, meta } }
    }

    #[test]
    fn mac_display_matches_swift() {
        assert_eq!(bind(Key::ArrowLeft, true, true, false, false).display(ModifierStyle::Mac), "⌃⌥←");
        assert_eq!(bind(Key::U, true, true, true, true).display(ModifierStyle::Mac), "⌃⌥⇧⌘U");
        assert_eq!(bind(Key::Minus, true, true, false, false).display(ModifierStyle::Mac), "⌃⌥\u{2212}");
        assert_eq!(bind(Key::Space, true, false, false, false).display(ModifierStyle::Mac), "⌃Space");
        assert_eq!(bind(Key::Equal, true, true, false, false).display(ModifierStyle::Mac), "⌃⌥=");
    }

    #[test]
    fn windows_display_uses_words() {
        assert_eq!(bind(Key::U, true, true, false, false).display(ModifierStyle::Windows), "Ctrl+Alt+U");
        assert_eq!(bind(Key::K, true, true, true, true).display(ModifierStyle::Windows), "Ctrl+Alt+Shift+Win+K");
        assert_eq!(bind(Key::ArrowUp, true, true, false, false).display(ModifierStyle::Windows), "Ctrl+Alt+↑");
    }

    #[test]
    fn default_hotkeys_cover_every_action_once() {
        let d = default_hotkeys();
        assert_eq!(d.len(), 10);
        for action in HotkeyAction::ALL {
            assert!(d.contains_key(&action), "{action:?}");
        }
    }

    #[test]
    fn default_hotkeys_use_ctrl_alt() {
        let ctrl_alt = Modifiers { ctrl: true, alt: true, ..Default::default() };
        let expected = [
            (HotkeyAction::SnapTop, Key::ArrowUp), (HotkeyAction::SnapBottom, Key::ArrowDown),
            (HotkeyAction::SnapLeft, Key::ArrowLeft), (HotkeyAction::SnapRight, Key::ArrowRight),
            (HotkeyAction::SnapTopLeft, Key::U), (HotkeyAction::SnapTopRight, Key::I),
            (HotkeyAction::SnapBottomLeft, Key::J), (HotkeyAction::SnapBottomRight, Key::K),
            (HotkeyAction::Bigger, Key::Equal), (HotkeyAction::Smaller, Key::Minus),
        ];
        let d = default_hotkeys();
        for (action, key) in expected {
            assert_eq!(d[&action], HotkeyBinding { key, modifiers: ctrl_alt }, "{action:?}");
        }
    }

    #[test]
    fn titles_match_swift() {
        assert_eq!(HotkeyAction::SnapTop.title(), "Snap to top");
        assert_eq!(HotkeyAction::SnapBottomRight.title(), "Snap to bottom-right");
        assert_eq!(HotkeyAction::Bigger.title(), "Bigger");
        assert_eq!(HotkeyAction::Smaller.title(), "Smaller");
    }
}
