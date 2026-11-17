//! Global hotkeys through the `global-hotkey` crate (Carbon
//! `RegisterEventHotKey` on the Mac, `RegisterHotKey` on Windows). Port of
//! `swift/Sources/ThaiKeyboard/HotkeyCenter.swift`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

pub use global_hotkey::hotkey::{Code, HotKey, Modifiers as HkModifiers};
use global_hotkey::GlobalHotKeyManager;
use tkv_core::{HotkeyAction, HotkeyBinding, Key, Modifiers};

/// The hotkey key code for `key`; `None` for keys that can't be bound (Fn).
pub fn hotkey_code(key: Key) -> Option<Code> {
    use Key::*;
    Some(match key {
        Backquote => Code::Backquote,
        Digit1 => Code::Digit1, Digit2 => Code::Digit2, Digit3 => Code::Digit3, Digit4 => Code::Digit4,
        Digit5 => Code::Digit5, Digit6 => Code::Digit6, Digit7 => Code::Digit7, Digit8 => Code::Digit8,
        Digit9 => Code::Digit9, Digit0 => Code::Digit0,
        Minus => Code::Minus, Equal => Code::Equal,
        Q => Code::KeyQ, W => Code::KeyW, E => Code::KeyE, R => Code::KeyR, T => Code::KeyT, Y => Code::KeyY,
        U => Code::KeyU, I => Code::KeyI, O => Code::KeyO, P => Code::KeyP,
        BracketLeft => Code::BracketLeft, BracketRight => Code::BracketRight, Backslash => Code::Backslash,
        A => Code::KeyA, S => Code::KeyS, D => Code::KeyD, F => Code::KeyF, G => Code::KeyG, H => Code::KeyH,
        J => Code::KeyJ, K => Code::KeyK, L => Code::KeyL, Semicolon => Code::Semicolon, Quote => Code::Quote,
        Z => Code::KeyZ, X => Code::KeyX, C => Code::KeyC, V => Code::KeyV, B => Code::KeyB, N => Code::KeyN,
        M => Code::KeyM, Comma => Code::Comma, Period => Code::Period, Slash => Code::Slash,
        Backspace => Code::Backspace, Tab => Code::Tab, Enter => Code::Enter, Space => Code::Space,
        ArrowLeft => Code::ArrowLeft, ArrowUp => Code::ArrowUp, ArrowDown => Code::ArrowDown,
        ArrowRight => Code::ArrowRight,
        CapsLock | ShiftLeft | ShiftRight | ControlLeft | AltLeft | AltRight | MetaLeft | MetaRight | Fn => return None,
    })
}

/// ⌘ on the Mac and the Windows key are `meta` in a binding and `SUPER`
/// to `global-hotkey` (`META`; its `SUPER` is deprecated, and both map
/// to cmdKey / MOD_WIN in global-hotkey 0.10).
pub fn hotkey_modifiers(m: Modifiers) -> HkModifiers {
    let mut out = HkModifiers::empty();
    out.set(HkModifiers::CONTROL, m.ctrl);
    out.set(HkModifiers::ALT, m.alt);
    out.set(HkModifiers::SHIFT, m.shift);
    out.set(HkModifiers::META, m.meta);
    out
}

/// Where hotkeys are registered: the system, or a fake in tests.
pub trait Registry {
    /// `false` when the system refuses (often: another app has it).
    fn register(&mut self, hotkey: HotKey) -> bool;
    fn unregister(&mut self, hotkey: HotKey);
}

impl Registry for GlobalHotKeyManager {
    fn register(&mut self, hotkey: HotKey) -> bool {
        GlobalHotKeyManager::register(self, hotkey).is_ok()
    }
    fn unregister(&mut self, hotkey: HotKey) {
        let _ = GlobalHotKeyManager::unregister(self, hotkey);
    }
}

/// The registered hotkeys and which action each one triggers.
pub struct HotkeyRegistrar<R: Registry = GlobalHotKeyManager> {
    registry: R,
    registered: Vec<HotKey>,
    actions: HashMap<u32, HotkeyAction>,
}

impl HotkeyRegistrar {
    /// The system registrar; `None` if the platform refuses to make one.
    pub fn new() -> Option<HotkeyRegistrar> {
        GlobalHotKeyManager::new().ok().map(HotkeyRegistrar::with_registry)
    }
}

impl<R: Registry> HotkeyRegistrar<R> {
    pub fn with_registry(registry: R) -> HotkeyRegistrar<R> {
        HotkeyRegistrar { registry, registered: vec![], actions: HashMap::new() }
    }

    /// Replaces every registered hotkey with `bindings`, unregistering the
    /// old ones first so a binding can move between actions. Returns the
    /// actions that couldn't be registered.
    pub fn register(&mut self, bindings: &BTreeMap<HotkeyAction, HotkeyBinding>) -> BTreeSet<HotkeyAction> {
        for hotkey in self.registered.drain(..) {
            self.registry.unregister(hotkey);
        }
        self.actions.clear();
        let mut failed = BTreeSet::new();
        for (&action, binding) in bindings {
            let Some(code) = hotkey_code(binding.key) else {
                failed.insert(action);
                continue;
            };
            let hotkey = HotKey::new(Some(hotkey_modifiers(binding.modifiers)), code);
            if self.actions.contains_key(&hotkey.id()) || !self.registry.register(hotkey) {
                failed.insert(action);
                continue;
            }
            self.registered.push(hotkey);
            self.actions.insert(hotkey.id(), action);
        }
        failed
    }

    /// The action a pressed hotkey's id belongs to.
    pub fn action_for(&self, id: u32) -> Option<HotkeyAction> {
        self.actions.get(&id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use tkv_core::{default_hotkeys, HotkeyAction, HotkeyBinding, Key, Modifiers};

    #[test]
    fn hotkey_codes_for_all_defaults() {
        for (action, binding) in default_hotkeys() {
            assert!(hotkey_code(binding.key).is_some(), "{action:?} has no code");
        }
        assert_eq!(hotkey_code(Key::ArrowLeft), Some(Code::ArrowLeft));
        assert_eq!(hotkey_code(Key::Q), Some(Code::KeyQ));
        assert_eq!(hotkey_code(Key::Digit0), Some(Code::Digit0));
        assert_eq!(hotkey_code(Key::Minus), Some(Code::Minus));
    }

    #[test]
    fn fn_has_no_hotkey_code() {
        assert_eq!(hotkey_code(Key::Fn), None);
    }

    #[test]
    fn modifiers_map_meta_to_cmd_and_windows_key() {
        let m = hotkey_modifiers(Modifiers { ctrl: true, alt: true, shift: true, meta: true });
        assert_eq!(m, HkModifiers::CONTROL | HkModifiers::ALT | HkModifiers::SHIFT | HkModifiers::META);
        assert_eq!(hotkey_modifiers(Modifiers::default()), HkModifiers::empty());
    }

    /// Records calls in order; refuses the ids in `refuse`.
    #[derive(Default)]
    struct FakeRegistry {
        log: Vec<String>,
        refuse: BTreeSet<u32>,
    }

    impl Registry for FakeRegistry {
        fn register(&mut self, hotkey: HotKey) -> bool {
            self.log.push(format!("reg {}", hotkey.id()));
            !self.refuse.contains(&hotkey.id())
        }
        fn unregister(&mut self, hotkey: HotKey) {
            self.log.push(format!("unreg {}", hotkey.id()));
        }
    }

    fn binding(key: Key) -> HotkeyBinding {
        HotkeyBinding { key, modifiers: Modifiers { ctrl: true, alt: true, ..Default::default() } }
    }

    #[test]
    fn reregister_unregisters_previous() {
        let mut registrar = HotkeyRegistrar::with_registry(FakeRegistry::default());
        let first = BTreeMap::from([(HotkeyAction::SnapLeft, binding(Key::ArrowLeft))]);
        assert!(registrar.register(&first).is_empty());
        let old_id = HotKey::new(Some(hotkey_modifiers(binding(Key::ArrowLeft).modifiers)), Code::ArrowLeft).id();
        assert_eq!(registrar.action_for(old_id), Some(HotkeyAction::SnapLeft));

        let second = BTreeMap::from([(HotkeyAction::SnapLeft, binding(Key::J))]);
        registrar.register(&second);
        let log = &registrar.registry.log;
        let unreg = log.iter().position(|l| *l == format!("unreg {old_id}")).expect("old one unregistered");
        let next_reg = log.iter().skip(1).position(|l| l.starts_with("reg")).map(|i| i + 1).unwrap();
        assert!(unreg < next_reg, "{log:?}");
        assert_eq!(registrar.action_for(old_id), None, "old id forgotten");
    }

    #[test]
    fn refused_or_unmappable_bindings_are_reported_failed() {
        let taken = HotKey::new(Some(hotkey_modifiers(binding(Key::ArrowUp).modifiers)), Code::ArrowUp).id();
        let mut registrar = HotkeyRegistrar::with_registry(FakeRegistry { refuse: BTreeSet::from([taken]), ..Default::default() });
        let bindings = BTreeMap::from([
            (HotkeyAction::SnapTop, binding(Key::ArrowUp)),
            (HotkeyAction::SnapBottom, binding(Key::ArrowDown)),
            (HotkeyAction::Bigger, binding(Key::Fn)),
        ]);
        let failed = registrar.register(&bindings);
        assert_eq!(failed, BTreeSet::from([HotkeyAction::SnapTop, HotkeyAction::Bigger]));
        assert_eq!(registrar.action_for(taken), None);
    }
}
