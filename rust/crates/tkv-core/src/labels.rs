use std::collections::HashMap;

use crate::key::Key;

/// The four states a character key can be typed in.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum KeyState {
    Plain,
    Shift,
    Caps,
    CapsShift,
}

impl KeyState {
    pub const ALL: [KeyState; 4] = [KeyState::Plain, KeyState::Shift, KeyState::Caps, KeyState::CapsShift];
}

/// Translates a key and modifier state into the characters a keyboard
/// layout types. The platform layer implements it on the live layout, so
/// labels always come from the system, never a hardcoded table.
pub trait KeyTranslator {
    fn characters(&self, key: Key, state: KeyState) -> String;
}

/// The labels for a set of character keys in all four states, read once
/// from a translator.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelTable {
    labels: HashMap<(Key, KeyState), String>,
    /// `true` when Caps Lock changes what at least one key types, i.e. some
    /// key's Caps label differs from its plain label.
    pub caps_changes_output: bool,
}

impl LabelTable {
    pub fn new(translator: &dyn KeyTranslator, keys: &[Key]) -> Self {
        let mut labels = HashMap::new();
        let mut caps_changes_output = false;
        for &key in keys {
            for state in KeyState::ALL {
                labels.insert((key, state), blank_if_control_only(translator.characters(key, state)));
            }
            if labels[&(key, KeyState::Caps)] != labels[&(key, KeyState::Plain)] {
                caps_changes_output = true;
            }
        }
        LabelTable { labels, caps_changes_output }
    }

    /// The label for `key` in `state`, or `""` when the layout gives
    /// nothing or only control characters.
    pub fn label(&self, key: Key, state: KeyState) -> &str {
        self.labels.get(&(key, state)).map(String::as_str).unwrap_or("")
    }
}

/// What the keyboard should show for character keys.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    /// The Thai layout's label for this state.
    Thai(KeyState),
    /// Caps Lock changes output and the user opted to see it.
    CapsOutput(KeyState),
    /// Caps Lock changes output and the user hasn't opted in: hide the
    /// keyboard rather than show misleading Thai labels.
    HiddenForCaps,
}

/// Picks the display mode from the live Shift and Caps Lock state. Caps
/// Lock is ignored when it changes nothing in the layout.
pub fn display_mode(shift: bool, caps_lock: bool, caps_changes_output: bool, show_caps_output: bool) -> DisplayMode {
    let state = |caps: bool| match (caps, shift) {
        (false, false) => KeyState::Plain,
        (false, true) => KeyState::Shift,
        (true, false) => KeyState::Caps,
        (true, true) => KeyState::CapsShift,
    };
    if !(caps_lock && caps_changes_output) {
        DisplayMode::Thai(state(false))
    } else if show_caps_output {
        DisplayMode::CapsOutput(state(true))
    } else {
        DisplayMode::HiddenForCaps
    }
}

fn blank_if_control_only(s: String) -> String {
    if s.chars().all(char::is_control) { String::new() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyState::*;

    struct Fake(HashMap<(Key, KeyState), &'static str>);

    impl KeyTranslator for Fake {
        fn characters(&self, key: Key, state: KeyState) -> String {
            self.0.get(&(key, state)).copied().unwrap_or("").to_string()
        }
    }

    fn fake(entries: &[(Key, [&'static str; 4])]) -> Fake {
        let mut map = HashMap::new();
        for (key, labels) in entries {
            for (state, label) in KeyState::ALL.iter().zip(labels) {
                map.insert((*key, *state), *label);
            }
        }
        Fake(map)
    }

    #[test]
    fn labels_come_from_translator() {
        let t = LabelTable::new(&fake(&[(Key::Q, ["ๆ", "๐", "q", "Q"])]), &[Key::Q]);
        assert_eq!(t.label(Key::Q, Plain), "ๆ");
        assert_eq!(t.label(Key::Q, Shift), "๐");
        assert_eq!(t.label(Key::Q, Caps), "q");
    }

    #[test]
    fn control_characters_become_blank() {
        let t = LabelTable::new(&fake(&[(Key::Q, ["\u{10}", "\u{1b}", "", ""])]), &[Key::Q]);
        assert_eq!(t.label(Key::Q, Plain), "");
        assert_eq!(t.label(Key::Q, Shift), "");
    }

    #[test]
    fn unknown_key_is_blank() {
        let t = LabelTable::new(&fake(&[]), &[Key::Q]);
        assert_eq!(t.label(Key::W, Plain), "");
    }

    #[test]
    fn caps_changes_output_false_when_caps_matches_plain() {
        let t = LabelTable::new(
            &fake(&[(Key::Q, ["ๆ", "๐", "ๆ", "๐"]), (Key::W, ["ไ", "ฺ", "ไ", "ฺ"])]),
            &[Key::Q, Key::W],
        );
        assert!(!t.caps_changes_output);
    }

    #[test]
    fn caps_changes_output_true_when_caps_differs() {
        let t = LabelTable::new(&fake(&[(Key::Q, ["ๆ", "๐", "q", "Q"])]), &[Key::Q]);
        assert!(t.caps_changes_output);
    }

    #[test]
    fn display_mode_plain_and_shift() {
        assert_eq!(display_mode(false, false, true, false), DisplayMode::Thai(Plain));
        assert_eq!(display_mode(true, false, true, false), DisplayMode::Thai(Shift));
    }

    #[test]
    fn caps_hides_by_default_when_it_changes_output() {
        assert_eq!(display_mode(false, true, true, false), DisplayMode::HiddenForCaps);
    }

    #[test]
    fn caps_shows_output_when_toggle_on() {
        assert_eq!(display_mode(true, true, true, true), DisplayMode::CapsOutput(CapsShift));
    }

    #[test]
    fn caps_ignored_when_it_changes_nothing() {
        assert_eq!(display_mode(false, true, false, false), DisplayMode::Thai(Plain));
    }
}
