//! The compatibility check: one plain-language line per thing that affects
//! whether the app works as expected, and which of those need the user.

use std::collections::BTreeSet;

use crate::hotkeys::HotkeyAction;
use crate::input_source::InputSourceInfo;

pub const KEY_PRESSES_NOT_ALLOWED_LINE: &str =
    "Key presses: not allowed — grant Input Monitoring in System Settings";
pub const NO_THAI_INSTALLED_LINE: &str =
    "No Thai keyboard installed — add one in Settings → Time & language → Language & region";

/// The physical keyboard family macOS reports.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MacKeyboardType {
    Ansi,
    Iso,
    Jis,
    Unknown,
}

/// What Windows can tell about the keyboard (`GetKeyboardType`): it can't
/// tell ANSI from ISO, only families such as Japanese and Korean.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WinKeyboardFamily {
    Standard,
    Japanese,
    Korean,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlatformStatus {
    Mac { keyboard: MacKeyboardType, input_monitoring: bool },
    Windows { keyboard: WinKeyboardFamily, thai_installed: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompatibilityReport {
    pub input_source: InputSourceInfo,
    pub platform: PlatformStatus,
    pub caps_changes_output: bool,
    pub failed_hotkeys: BTreeSet<HotkeyAction>,
}

impl CompatibilityReport {
    /// Every line, in a fixed order: input source, (Windows: no Thai
    /// installed), keyboard, key presses, Caps Lock, failed hotkeys.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![self.input_source_line()];
        if self.no_thai_installed() {
            lines.push(NO_THAI_INSTALLED_LINE.to_string());
        }
        lines.push(self.keyboard_line());
        lines.push(self.key_presses_line());
        lines.push(self.caps_lock_line());
        lines.extend(self.failed_hotkeys_line());
        lines
    }

    /// The lines the user can act on: keyboard mismatch, missing permission,
    /// no Thai keyboard installed, hotkeys taken by another app.
    pub fn action_items(&self) -> Vec<String> {
        let mut items = Vec::new();
        if self.no_thai_installed() {
            items.push(NO_THAI_INSTALLED_LINE.to_string());
        }
        if self.keyboard_mismatch() {
            items.push(self.keyboard_line());
        }
        if let PlatformStatus::Mac { input_monitoring: false, .. } = self.platform {
            items.push(KEY_PRESSES_NOT_ALLOWED_LINE.to_string());
        }
        items.extend(self.failed_hotkeys_line());
        items
    }

    fn no_thai_installed(&self) -> bool {
        matches!(self.platform, PlatformStatus::Windows { thai_installed: false, .. })
    }

    fn keyboard_mismatch(&self) -> bool {
        match self.platform {
            PlatformStatus::Mac { keyboard, .. } => keyboard != MacKeyboardType::Ansi,
            PlatformStatus::Windows { keyboard, .. } => keyboard != WinKeyboardFamily::Standard,
        }
    }

    fn input_source_line(&self) -> String {
        let name = &self.input_source.name;
        if self.input_source.is_thai {
            format!("Input source: {name} — counts as Thai")
        } else {
            format!("Input source: {name} — not Thai, keyboard hidden")
        }
    }

    fn keyboard_line(&self) -> String {
        match self.platform {
            PlatformStatus::Mac { keyboard: MacKeyboardType::Ansi, .. } => "Keyboard: MacBook (ANSI) — matches".into(),
            PlatformStatus::Mac { keyboard, .. } => {
                let name = match keyboard {
                    MacKeyboardType::Ansi => "ANSI",
                    MacKeyboardType::Iso => "ISO",
                    MacKeyboardType::Jis => "JIS",
                    MacKeyboardType::Unknown => "unknown",
                };
                format!("Keyboard: {name} — drawn as MacBook ANSI, may not match your keys")
            }
            PlatformStatus::Windows { keyboard: WinKeyboardFamily::Standard, .. } => {
                "Keyboard: drawn as a US (ANSI) 75% layout".into()
            }
            PlatformStatus::Windows { keyboard, .. } => {
                let name = if keyboard == WinKeyboardFamily::Japanese { "Japanese" } else { "Korean" };
                format!("Keyboard: {name} — drawn as a US (ANSI) 75% layout, may not match your keys")
            }
        }
    }

    fn key_presses_line(&self) -> String {
        match self.platform {
            PlatformStatus::Mac { input_monitoring: true, .. } => "Key presses: allowed".into(),
            PlatformStatus::Mac { input_monitoring: false, .. } => KEY_PRESSES_NOT_ALLOWED_LINE.into(),
            PlatformStatus::Windows { .. } => "Key presses: watched (not in apps run as administrator)".into(),
        }
    }

    fn caps_lock_line(&self) -> String {
        if self.caps_changes_output {
            "Caps Lock: types different characters in this layout".into()
        } else {
            "Caps Lock: no effect in this layout".into()
        }
    }

    /// `None` when nothing failed; otherwise the titles in `HotkeyAction::ALL` order.
    fn failed_hotkeys_line(&self) -> Option<String> {
        if self.failed_hotkeys.is_empty() {
            return None;
        }
        let titles: Vec<&str> = HotkeyAction::ALL
            .iter()
            .filter(|a| self.failed_hotkeys.contains(a))
            .map(|a| a.title())
            .collect();
        Some(format!("Hotkeys in use by another app: {}", titles.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mac(is_thai: bool, keyboard: MacKeyboardType, input_monitoring: bool, failed: &[HotkeyAction]) -> CompatibilityReport {
        CompatibilityReport {
            input_source: InputSourceInfo { id: "com.apple.keylayout.Thai".into(), name: "Thai".into(), is_thai },
            platform: PlatformStatus::Mac { keyboard, input_monitoring },
            caps_changes_output: true,
            failed_hotkeys: failed.iter().copied().collect(),
        }
    }

    fn win(keyboard: WinKeyboardFamily, thai_installed: bool) -> CompatibilityReport {
        CompatibilityReport {
            input_source: InputSourceInfo { id: "0000041E".into(), name: "Thai Kedmanee".into(), is_thai: true },
            platform: PlatformStatus::Windows { keyboard, thai_installed },
            caps_changes_output: false,
            failed_hotkeys: BTreeSet::new(),
        }
    }

    #[test]
    fn all_good_has_no_action_items() {
        let r = mac(true, MacKeyboardType::Ansi, true, &[]);
        assert_eq!(r.lines().len(), 4);
        assert!(r.action_items().is_empty());
        assert_eq!(r.lines()[3], "Caps Lock: types different characters in this layout");
    }

    #[test]
    fn missing_permission_is_action_item() {
        let r = mac(true, MacKeyboardType::Ansi, false, &[]);
        assert_eq!(r.action_items(), vec![KEY_PRESSES_NOT_ALLOWED_LINE.to_string()]);
    }

    #[test]
    fn iso_keyboard_is_action_item() {
        let r = mac(true, MacKeyboardType::Iso, true, &[]);
        assert!(r.action_items().contains(&"Keyboard: ISO — drawn as MacBook ANSI, may not match your keys".to_string()));
    }

    #[test]
    fn report_lists_failed_hotkeys() {
        let r = mac(true, MacKeyboardType::Ansi, true, &[HotkeyAction::SnapLeft, HotkeyAction::SnapTop]);
        let lines = r.lines();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[4], "Hotkeys in use by another app: Snap to top, Snap to left");
        assert!(r.action_items().contains(&lines[4]));
    }

    #[test]
    fn not_thai_line() {
        let r = mac(false, MacKeyboardType::Ansi, true, &[]);
        assert!(r.lines()[0].ends_with("— not Thai, keyboard hidden"));
    }

    #[test]
    fn mac_lines_match_swift() {
        let r = mac(true, MacKeyboardType::Ansi, true, &[]);
        assert_eq!(r.lines(), vec![
            "Input source: Thai — counts as Thai",
            "Keyboard: MacBook (ANSI) — matches",
            "Key presses: allowed",
            "Caps Lock: types different characters in this layout",
        ]);
    }

    #[test]
    fn windows_all_good_lines() {
        let r = win(WinKeyboardFamily::Standard, true);
        assert_eq!(r.lines(), vec![
            "Input source: Thai Kedmanee — counts as Thai",
            "Keyboard: drawn as a US (ANSI) 75% layout",
            "Key presses: watched (not in apps run as administrator)",
            "Caps Lock: no effect in this layout",
        ]);
        assert!(r.action_items().is_empty());
    }

    #[test]
    fn windows_japanese_keyboard_is_action_item() {
        let line = "Keyboard: Japanese — drawn as a US (ANSI) 75% layout, may not match your keys".to_string();
        assert!(win(WinKeyboardFamily::Japanese, true).action_items().contains(&line));
        let korean = "Keyboard: Korean — drawn as a US (ANSI) 75% layout, may not match your keys".to_string();
        assert!(win(WinKeyboardFamily::Korean, true).action_items().contains(&korean));
    }

    #[test]
    fn windows_no_thai_installed_is_action_item() {
        let r = win(WinKeyboardFamily::Standard, false);
        assert_eq!(r.lines()[1], NO_THAI_INSTALLED_LINE);
        assert_eq!(r.action_items(), vec![NO_THAI_INSTALLED_LINE.to_string()]);
    }
}
