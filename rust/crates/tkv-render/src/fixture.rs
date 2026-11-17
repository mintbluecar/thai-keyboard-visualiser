//! **Test and snapshot use only.** The macOS Thai (Kedmanee) layout, dumped
//! once from a Mac by `tools/dump-mac-thai-layout.swift`, so snapshots of
//! either keyboard can be rendered anywhere. The running app never uses
//! this: it always reads the live layout.

use std::collections::HashMap;

use tkv_core::{Key, KeyState, KeyTranslator, LabelTable};

struct Fixture(HashMap<Key, [String; 4]>);

impl KeyTranslator for Fixture {
    fn characters(&self, key: Key, state: KeyState) -> String {
        let i = KeyState::ALL.iter().position(|&s| s == state).expect("all states listed");
        self.0.get(&key).map(|v| v[i].clone()).unwrap_or_default()
    }
}

/// Labels for the 47 character keys from the fixture.
pub fn kedmanee() -> LabelTable {
    let map: HashMap<Key, [String; 4]> =
        serde_json::from_str(include_str!("../fixtures/kedmanee-mac.json")).expect("fixture is valid JSON");
    let keys: Vec<Key> = map.keys().copied().collect();
    LabelTable::new(&Fixture(map), &keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_matches_mac_layout() {
        let t = kedmanee();
        assert_eq!(t.label(Key::Q, KeyState::Plain), "ๆ");
        assert_eq!(t.label(Key::Q, KeyState::Shift), "๐");
        assert_eq!(t.label(Key::Q, KeyState::Caps), "q");
        assert_eq!(t.label(Key::Y, KeyState::Plain), "\u{0E31}");
        assert!(t.caps_changes_output);
    }
}
