use std::collections::BTreeSet;

use crate::key::Key;

/// The keys currently held down, plus Shift and Caps Lock, as reported by
/// the live key event stream.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PressedKeys {
    keys: BTreeSet<Key>,
    shift: bool,
    caps_lock: bool,
}

impl PressedKeys {
    pub fn key_down(&mut self, key: Key) {
        self.keys.insert(key);
    }

    pub fn key_up(&mut self, key: Key) {
        self.keys.remove(&key);
    }

    /// Takes Shift and Caps Lock straight from the system's modifier state
    /// rather than counting presses, so a missed event can't leave them stuck.
    pub fn flags_changed(&mut self, shift: bool, caps_lock: bool) {
        self.shift = shift;
        self.caps_lock = caps_lock;
    }

    /// `true` while any key, Shift or Caps Lock is on: a missed event (macOS
    /// Secure Event Input, Windows apps run as administrator) could leave
    /// something wrongly lit, so the caller keeps checking the system's own
    /// key state.
    pub fn needs_reconcile(&self) -> bool {
        !self.keys.is_empty() || self.shift || self.caps_lock
    }

    /// Drops every held key that `is_down` (the system's key state) says is
    /// no longer down. Never adds keys: a press only counts once its event
    /// arrives.
    pub fn reconcile(&mut self, is_down: impl Fn(Key) -> bool) {
        self.keys.retain(|&k| is_down(k));
    }

    /// Clears held keys and Shift, e.g. when the input source changes or the
    /// keyboard is shown. Caps Lock is latched, not held, so it is kept.
    pub fn reset(&mut self) {
        self.keys.clear();
        self.shift = false;
    }

    pub fn keys(&self) -> &BTreeSet<Key> {
        &self.keys
    }

    pub fn shift(&self) -> bool {
        self.shift
    }

    pub fn caps_lock(&self) -> bool {
        self.caps_lock
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(keys: &[Key]) -> BTreeSet<Key> {
        keys.iter().copied().collect()
    }

    #[test]
    fn down_up_tracks_keys() {
        let mut p = PressedKeys::default();
        p.key_down(Key::Q);
        assert_eq!(p.keys(), &set(&[Key::Q]));
        p.key_up(Key::Q);
        assert_eq!(p.keys(), &set(&[]));
    }

    #[test]
    fn flags_from_event_not_counting() {
        let mut p = PressedKeys::default();
        p.flags_changed(true, false);
        p.flags_changed(true, false);
        assert!(p.shift());
    }

    #[test]
    fn reset_clears_pressed_keys() {
        let mut p = PressedKeys::default();
        p.key_down(Key::Q);
        p.flags_changed(true, true);
        p.reset();
        assert_eq!(p.keys(), &set(&[]));
        assert!(!p.shift());
    }

    #[test]
    fn reset_keeps_caps_lock_since_it_is_a_latched_state() {
        let mut p = PressedKeys::default();
        p.flags_changed(false, true);
        p.reset();
        assert!(p.caps_lock());
    }

    #[test]
    fn reconcile_drops_keys_the_system_no_longer_reports_down() {
        let mut p = PressedKeys::default();
        p.key_down(Key::Q);
        p.key_down(Key::Tab);
        p.reconcile(|k| k == Key::Q);
        assert_eq!(p.keys(), &set(&[Key::Q]));
    }

    #[test]
    fn reconcile_never_adds_keys() {
        let mut p = PressedKeys::default();
        p.reconcile(|_| true);
        assert_eq!(p.keys(), &set(&[]));
    }

    #[test]
    fn needs_reconcile_while_anything_is_held_or_latched() {
        let mut p = PressedKeys::default();
        assert!(!p.needs_reconcile());
        p.key_down(Key::Tab);
        assert!(p.needs_reconcile());
        p.key_up(Key::Tab);
        p.flags_changed(true, false);
        assert!(p.needs_reconcile());
        p.flags_changed(false, true);
        assert!(p.needs_reconcile());
        p.flags_changed(false, false);
        assert!(!p.needs_reconcile());
    }
}
