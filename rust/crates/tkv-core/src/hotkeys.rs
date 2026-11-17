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
