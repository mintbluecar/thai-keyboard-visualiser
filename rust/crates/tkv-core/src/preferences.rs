use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::hotkeys::{default_hotkeys, HotkeyAction, HotkeyBinding};
use crate::rect::Rect;

const MIN_OPACITY: f64 = 0.2;
const MAX_OPACITY: f64 = 1.0;

/// The user's settings, stored as JSON. A missing or corrupt file, or a
/// bad field, reads back as the documented default rather than failing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    /// `None` means the system Thai font.
    pub font_family: Option<String>,
    /// 0.2–1.0; use `set_opacity` so it stays clamped.
    pub opacity: f64,
    /// `None` until the window has been placed.
    pub frame: Option<Rect>,
    pub show_caps_output: bool,
    pub start_at_login: bool,
    pub hotkeys: BTreeMap<HotkeyAction, HotkeyBinding>,
    /// Set once the first-launch login-item setup has run.
    pub first_launch_done: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            font_family: None,
            opacity: 0.9,
            frame: None,
            show_caps_output: false,
            start_at_login: true,
            hotkeys: default_hotkeys(),
            first_launch_done: false,
        }
    }
}

impl Preferences {
    /// Reads `path`. Each field is read on its own, so one bad field only
    /// resets that field.
    pub fn load(path: &Path) -> Preferences {
        let defaults = Preferences::default();
        let value: serde_json::Value = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(serde_json::Value::Null);
        let field = |name: &str| value.get(name).cloned();
        fn parse<T: serde::de::DeserializeOwned>(v: Option<serde_json::Value>) -> Option<T> {
            v.and_then(|v| serde_json::from_value(v).ok())
        }

        let mut hotkeys = BTreeMap::new();
        if let Some(serde_json::Value::Object(map)) = field("hotkeys") {
            for (name, binding) in map {
                let action = parse::<HotkeyAction>(Some(serde_json::Value::String(name)));
                if let (Some(action), Some(binding)) = (action, parse::<HotkeyBinding>(Some(binding))) {
                    hotkeys.insert(action, binding);
                }
            }
        }
        let hotkeys = if hotkeys.is_empty() {
            defaults.hotkeys
        } else {
            let mut merged = default_hotkeys();
            merged.extend(hotkeys);
            merged
        };

        Preferences {
            font_family: parse(field("font_family")).unwrap_or(defaults.font_family),
            opacity: clamp_opacity(parse(field("opacity")).unwrap_or(defaults.opacity)),
            // A frame with no area (hand-edited, or a bad write) can't be
            // repaired by clamping, so it reads as no saved frame.
            frame: parse::<Rect>(field("frame")).filter(|r| r.w > 0.0 && r.h > 0.0).or(defaults.frame),
            show_caps_output: parse(field("show_caps_output")).unwrap_or(defaults.show_caps_output),
            start_at_login: parse(field("start_at_login")).unwrap_or(defaults.start_at_login),
            hotkeys,
            first_launch_done: parse(field("first_launch_done")).unwrap_or(defaults.first_launch_done),
        }
    }

    /// Writes atomically: a temporary file beside `path`, then a rename.
    /// Creates the parent folder if needed.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }

    pub fn set_opacity(&mut self, value: f64) {
        self.opacity = clamp_opacity(value);
    }
}

fn clamp_opacity(value: f64) -> f64 {
    if value.is_nan() { 0.9 } else { value.clamp(MIN_OPACITY, MAX_OPACITY) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hotkeys::Modifiers;
    use crate::key::Key;

    #[test]
    fn saved_frame_without_positive_size_loads_as_none() {
        let path = temp_path();
        write(&path, r#"{"frame": {"x":0,"y":0,"w":0,"h":-5}, "opacity": 0.5}"#);
        let p = Preferences::load(&path);
        assert_eq!(p.frame, None);
        assert_eq!(p.opacity, 0.5);
        write(&path, r#"{"frame": {"x":10,"y":20,"w":400,"h":150}}"#);
        assert_eq!(Preferences::load(&path).frame, Some(Rect { x: 10.0, y: 20.0, w: 400.0, h: 150.0 }));
    }
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn temp_path() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tkv-prefs-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn defaults() {
        let p = Preferences::default();
        assert_eq!(p.font_family, None);
        assert_eq!(p.opacity, 0.9);
        assert_eq!(p.frame, None);
        assert!(!p.show_caps_output);
        assert!(p.start_at_login);
        assert_eq!(p.hotkeys, default_hotkeys());
        assert!(!p.first_launch_done);
    }

    #[test]
    #[allow(clippy::field_reassign_with_default)] // reads as the Swift test it ports
    fn round_trip() {
        let path = temp_path();
        let mut p = Preferences::default();
        p.font_family = Some("Sukhumvit Set".into());
        p.set_opacity(0.5);
        p.frame = Some(Rect::new(10.0, 20.0, 300.0, 150.0));
        p.show_caps_output = true;
        p.start_at_login = false;
        p.first_launch_done = true;
        p.hotkeys.insert(
            HotkeyAction::Bigger,
            HotkeyBinding { key: Key::B, modifiers: Modifiers { meta: true, ..Default::default() } },
        );
        p.save(&path).unwrap();
        assert_eq!(Preferences::load(&path), p);
    }

    #[test]
    fn opacity_clamped() {
        let mut p = Preferences::default();
        p.set_opacity(0.0);
        assert_eq!(p.opacity, 0.2);
        p.set_opacity(3.0);
        assert_eq!(p.opacity, 1.0);
        let path = temp_path();
        write(&path, r#"{"opacity": 7}"#);
        assert_eq!(Preferences::load(&path).opacity, 1.0);
    }

    #[test]
    fn missing_file_reads_defaults() {
        assert_eq!(Preferences::load(&temp_path()), Preferences::default());
    }

    #[test]
    fn corrupt_file_reads_defaults() {
        let path = temp_path();
        write(&path, r#"{"opacity": "x""#);
        assert_eq!(Preferences::load(&path), Preferences::default());
    }

    #[test]
    fn partial_file_keeps_valid_fields() {
        let path = temp_path();
        write(&path, r#"{"opacity": 0.5, "show_caps_output": "yes", "font_family": 3}"#);
        let p = Preferences::load(&path);
        assert_eq!(p.opacity, 0.5);
        assert!(!p.show_caps_output);
        assert_eq!(p.font_family, None);
    }

    #[test]
    fn unknown_hotkey_action_ignored() {
        let path = temp_path();
        write(&path, r#"{"hotkeys": {
            "bogus": {"key": "Q", "modifiers": {"ctrl": true, "alt": false, "shift": false, "meta": false}},
            "bigger": {"key": "B", "modifiers": {"ctrl": true, "alt": false, "shift": false, "meta": false}},
            "smaller": {"key": "NotAKey", "modifiers": {}}
        }}"#);
        let p = Preferences::load(&path);
        assert_eq!(p.hotkeys[&HotkeyAction::Bigger].key, Key::B);
        assert_eq!(p.hotkeys[&HotkeyAction::Smaller], default_hotkeys()[&HotkeyAction::Smaller]);
        assert_eq!(p.hotkeys[&HotkeyAction::SnapTop], default_hotkeys()[&HotkeyAction::SnapTop]);
        assert_eq!(p.hotkeys.len(), 10);
    }

    #[test]
    fn empty_hotkeys_reads_defaults() {
        let path = temp_path();
        write(&path, r#"{"hotkeys": {}}"#);
        assert_eq!(Preferences::load(&path).hotkeys, default_hotkeys());
    }

    #[test]
    fn save_is_atomic() {
        let path = temp_path();
        Preferences::default().save(&path).unwrap();
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|n| n != "settings.json")
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }
}
