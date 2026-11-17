//! The Settings window (Slint), as Swift's `SettingsView`, and the hotkey
//! recorder's rules from `HotkeyRecorder.swift`.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use slint::platform::Key as SlintKey;
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use tiny_skia::{Color, Pixmap};
use tkv_core::{HotkeyAction, HotkeyBinding, Key, ModifierStyle, Modifiers};

use crate::app::{Event, SettingsChange, SettingsSnapshot};

slint::include_modules!();

/// What a key press while recording a hotkey means.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordOutcome {
    Bound(HotkeyBinding),
    /// Esc: stop recording, keep the old binding.
    Cancelled,
    /// No ⌃/⌥/⌘ (Ctrl/Alt/Windows); keep recording.
    NeedsModifier,
    /// Text that isn't a US key (Option-composed, another layout); keep recording.
    UnknownKey,
    /// A modifier pressed on its own, on the way to a combination.
    ModifierOnly,
}

/// The US key a Slint key event's text comes from, Shift or not.
fn key_for_text(text: &str) -> Option<Key> {
    let mut chars = text.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return None };
    use Key::*;
    const SPECIAL: [(SlintKey, Key); 7] = [
        (SlintKey::LeftArrow, ArrowLeft),
        (SlintKey::RightArrow, ArrowRight),
        (SlintKey::UpArrow, ArrowUp),
        (SlintKey::DownArrow, ArrowDown),
        (SlintKey::Tab, Tab),
        (SlintKey::Return, Enter),
        (SlintKey::Backspace, Backspace),
    ];
    if let Some((_, key)) = SPECIAL.iter().find(|(k, _)| char::from(*k) == c) {
        return Some(*key);
    }
    let shifted = [
        ('~', Backquote), ('!', Digit1), ('@', Digit2), ('#', Digit3), ('$', Digit4), ('%', Digit5),
        ('^', Digit6), ('&', Digit7), ('*', Digit8), ('(', Digit9), (')', Digit0), ('_', Minus), ('+', Equal),
        ('{', BracketLeft), ('}', BracketRight), ('|', Backslash), (':', Semicolon), ('"', Quote),
        ('<', Comma), ('>', Period), ('?', Slash), (' ', Space), (SlintKey::Delete.into(), Backspace),
    ];
    if let Some((_, key)) = shifted.iter().find(|(s, _)| *s == c) {
        return Some(*key);
    }
    let upper = c.to_ascii_uppercase().to_string();
    // Letters, digits and unshifted punctuation: every key with a US legend.
    tkv_core::Geometry::macbook_ansi().character_keys().into_iter().find(|k| k.us_legend() == Some(upper.as_str()))
}

const MODIFIER_KEYS: [SlintKey; 9] = [
    SlintKey::Shift,
    SlintKey::ShiftR,
    SlintKey::Control,
    SlintKey::ControlR,
    SlintKey::Alt,
    SlintKey::AltGr,
    SlintKey::Meta,
    SlintKey::MetaR,
    SlintKey::CapsLock,
];

/// Swift's recorder rules: Esc cancels; at least one of ⌃⌥⌘ (Ctrl, Alt,
/// Windows) is needed, Shift alone isn't enough; the key must be one a
/// hotkey can use. The modifiers are the real keys (see `real_ctrl_meta`).
pub fn recorded_binding(text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> RecordOutcome {
    if text == char::from(SlintKey::Escape).to_string() {
        return RecordOutcome::Cancelled;
    }
    if MODIFIER_KEYS.iter().any(|k| text == char::from(*k).to_string()) {
        return RecordOutcome::ModifierOnly;
    }
    if !(ctrl || alt || meta) {
        return RecordOutcome::NeedsModifier;
    }
    match key_for_text(text) {
        Some(key) => RecordOutcome::Bound(HotkeyBinding { key, modifiers: Modifiers { ctrl, alt, shift, meta } }),
        None => RecordOutcome::UnknownKey,
    }
}

/// As `recorded_binding`, but the text is looked up in `layout` (text →
/// key for the current input source) before the US legends, so a hotkey
/// records the key pressed while Thai (or any non-US layout) is on.
pub fn recorded_binding_in_layout(
    text: &str,
    ctrl: bool,
    alt: bool,
    shift: bool,
    meta: bool,
    layout: &std::collections::BTreeMap<String, Key>,
) -> RecordOutcome {
    // The layout first: Kedmanee types "-" on Backquote, which the US
    // legends would read as Minus.
    match (recorded_binding(text, ctrl, alt, shift, meta), layout.get(text)) {
        (RecordOutcome::Bound(_) | RecordOutcome::UnknownKey, Some(&key)) => {
            RecordOutcome::Bound(HotkeyBinding { key, modifiers: Modifiers { ctrl, alt, shift, meta } })
        }
        (outcome, _) => outcome,
    }
}

/// Slint reports ⌘ as `control` and ⌃ as `meta` on Apple platforms
/// (`KeyboardModifiers` docs); this gives (Control key, ⌘/Windows key).
pub fn real_ctrl_meta(control: bool, meta: bool, apple: bool) -> (bool, bool) {
    if apple {
        (meta, control)
    } else {
        (control, meta)
    }
}

/// The note shown while recording, if any.
pub fn recorder_hint(outcome: &RecordOutcome, style: ModifierStyle) -> Option<&'static str> {
    match (outcome, style) {
        (RecordOutcome::NeedsModifier, ModifierStyle::Mac) => Some("Hold ⌃, ⌥ or ⌘ with the key"),
        (RecordOutcome::NeedsModifier, ModifierStyle::Windows) => Some("Hold Ctrl, Alt or Windows with the key"),
        (RecordOutcome::UnknownKey, _) => Some("Use a letter, digit, punctuation or arrow key"),
        _ => None,
    }
}

/// The sample's width in logical pixels: the window less its padding.
const SAMPLE_WIDTH: f32 = 420.0;
const SAMPLE_HEIGHT: f32 = 44.0;

struct State {
    snapshot: SettingsSnapshot,
    recording: Option<HotkeyAction>,
    hint: Option<&'static str>,
    style: ModifierStyle,
    send: Rc<dyn Fn(Event)>,
}

impl State {
    fn rows(&self) -> Vec<HotkeyRowData> {
        HotkeyAction::ALL
            .iter()
            .map(|&action| HotkeyRowData {
                title: action.title().into(),
                binding: self.snapshot.hotkeys.get(&action).map_or("Record".into(), |b| b.display(self.style)).into(),
                failed: self.snapshot.failed_hotkeys.contains(&action),
                recording: self.recording == Some(action),
                hint: self.hint.filter(|_| self.recording == Some(action)).unwrap_or("").into(),
            })
            .collect()
    }

    fn settings(&self, change: SettingsChange) {
        (self.send)(Event::Settings(change));
    }

    /// A key press while a row records.
    fn recorder_key(&mut self, text: &str, control: bool, alt: bool, shift: bool, meta: bool) {
        let Some(action) = self.recording else { return };
        let (ctrl, meta) = real_ctrl_meta(control, meta, cfg!(target_os = "macos"));
        let outcome = recorded_binding_in_layout(text, ctrl, alt, shift, meta, &self.snapshot.layout_keys);
        match outcome {
            RecordOutcome::Bound(binding) => {
                self.recording = None;
                self.hint = None;
                let mut hotkeys = self.snapshot.hotkeys.clone();
                hotkeys.insert(action, binding);
                self.settings(SettingsChange::Hotkeys(hotkeys));
            }
            RecordOutcome::Cancelled => {
                self.recording = None;
                self.hint = None;
            }
            RecordOutcome::ModifierOnly => {}
            other => self.hint = recorder_hint(&other, self.style),
        }
    }
}

/// The Settings window. Every control sends its change through `send` at once.
pub struct SettingsWindow {
    ui: SettingsUi,
    state: Rc<RefCell<State>>,
}

impl SettingsWindow {
    /// `redraw_sample` is called when the sample must be redrawn (theme change).
    pub fn new(send: Rc<dyn Fn(Event)>, redraw_sample: Rc<dyn Fn()>, style: ModifierStyle) -> Result<SettingsWindow, String> {
        let ui = SettingsUi::new().map_err(|e| e.to_string())?;
        ui.on_appearance_changed(move || redraw_sample());
        let state = Rc::new(RefCell::new(State { snapshot: SettingsSnapshot::default(), recording: None, hint: None, style, send }));
        let (prompt, mono) = match style {
            ModifierStyle::Mac => ("Press a key with ⌃, ⌥ or ⌘ — Esc cancels", "Menlo"),
            ModifierStyle::Windows => ("Press a key with Ctrl, Alt or Windows — Esc cancels", "Consolas"),
        };
        ui.set_record_prompt(prompt.into());
        ui.set_mono_font(mono.into());

        let st = state.clone();
        ui.on_font_selected(move |index| {
            let st = st.borrow();
            let family = usize::try_from(index - 1).ok().and_then(|i| st.snapshot.families.get(i).cloned());
            st.settings(SettingsChange::Font(family));
        });
        let st = state.clone();
        ui.on_opacity_changed(move |v| st.borrow().settings(SettingsChange::Opacity(v as f64 / 100.0)));
        let st = state.clone();
        ui.on_size_changed(move |v| st.borrow().settings(SettingsChange::SizePercent(v as f64)));
        let st = state.clone();
        ui.on_caps_output_toggled(move |on| st.borrow().settings(SettingsChange::ShowCapsOutput(on)));
        let st = state.clone();
        ui.on_login_toggled(move |on| st.borrow().settings(SettingsChange::StartAtLogin(on)));
        let st = state.clone();
        ui.on_reset_hotkeys(move || {
            let mut st = st.borrow_mut();
            st.recording = None;
            st.settings(SettingsChange::ResetHotkeys);
        });
        let (st, weak) = (state.clone(), ui.as_weak());
        ui.on_record(move |index| {
            let mut st = st.borrow_mut();
            st.recording = usize::try_from(index).ok().and_then(|i| HotkeyAction::ALL.get(i).copied());
            st.hint = None;
            if let Some(ui) = weak.upgrade() {
                ui.set_hotkeys(ModelRc::new(VecModel::from(st.rows())));
            }
        });
        let (st, weak) = (state.clone(), ui.as_weak());
        ui.on_recorder_key(move |text, control, alt, shift, meta| {
            let mut st = st.borrow_mut();
            st.recorder_key(&text, control, alt, shift, meta);
            if let Some(ui) = weak.upgrade() {
                ui.set_hotkeys(ModelRc::new(VecModel::from(st.rows())));
            }
        });
        // Closing stops recording, as Swift's `onDisappear`.
        let st = state.clone();
        ui.window().on_close_requested(move || {
            st.borrow_mut().recording = None;
            slint::CloseRequestResponse::HideWindow
        });
        Ok(SettingsWindow { ui, state })
    }

    pub fn show(&self) -> Result<(), String> {
        self.ui.show().map_err(|e| e.to_string())
    }

    pub fn is_visible(&self) -> bool {
        self.ui.window().is_visible()
    }

    /// The font sample's size in pixels, its scale, and its colour (the
    /// palette's text colour) for `App::font_sample`.
    pub fn sample_spec(&self) -> (u32, u32, f32, Color) {
        let scale = self.ui.window().scale_factor();
        let c = self.ui.get_foreground().color();
        let color = Color::from_rgba8(c.red(), c.green(), c.blue(), c.alpha());
        ((SAMPLE_WIDTH * scale).round() as u32, (SAMPLE_HEIGHT * scale).round() as u32, scale, color)
    }

    pub fn refresh(&self, snapshot: &SettingsSnapshot, sample: &Pixmap) {
        let mut st = self.state.borrow_mut();
        st.snapshot = snapshot.clone();
        let ui = &self.ui;
        let choices: Vec<SharedString> =
            std::iter::once("System Thai".into()).chain(snapshot.families.iter().map(SharedString::from)).collect();
        ui.set_font_choices(ModelRc::new(VecModel::from(choices)));
        let index = snapshot.font_family.as_ref().and_then(|f| snapshot.families.iter().position(|x| x == f));
        ui.set_font_index(index.map_or(0, |i| i as i32 + 1));
        let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &tkv_render::to_straight_rgba(sample),
            sample.width(),
            sample.height(),
        );
        ui.set_font_sample(Image::from_rgba8(buffer));
        ui.set_opacity_percent(snapshot.opacity_percent as f32);
        ui.set_size_percent(snapshot.size_percent as f32);
        ui.set_show_caps_output(snapshot.show_caps_output);
        ui.set_start_at_login(snapshot.start_at_login);
        ui.set_login_error(snapshot.start_at_login_error.clone().unwrap_or_default().into());
        ui.set_hotkeys(ModelRc::new(VecModel::from(st.rows())));
        let lines: Vec<SharedString> = snapshot.compatibility_lines.iter().map(SharedString::from).collect();
        ui.set_compatibility_lines(ModelRc::new(VecModel::from(lines)));
    }

    /// Grows the window to show every section (for a snapshot).
    pub fn expand_to_content(&self) {
        let height = self.ui.get_content_height();
        self.ui.window().set_size(slint::LogicalSize::new(460.0, height));
    }

    /// Saves what the window shows as a PNG (`--open-settings --snapshot`).
    pub fn save_snapshot(&self, out: &Path) -> Result<(), String> {
        let shot = self.ui.window().take_snapshot().map_err(|e| e.to_string())?;
        let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), shot.width(), shot.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(shot.as_bytes()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::platform::Key as SlintKey;
    use tkv_core::{HotkeyBinding, Key, ModifierStyle, Modifiers};

    fn text(k: SlintKey) -> String {
        char::from(k).to_string()
    }

    fn bound(t: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Option<HotkeyBinding> {
        match recorded_binding(t, ctrl, alt, shift, meta) {
            RecordOutcome::Bound(b) => Some(b),
            _ => None,
        }
    }

    #[test]
    fn letters_digits_punctuation_and_arrows_map() {
        let ca = Modifiers { ctrl: true, alt: true, ..Default::default() };
        for (t, key) in [
            ("q", Key::Q),
            ("Q", Key::Q),
            ("7", Key::Digit7),
            ("-", Key::Minus),
            ("/", Key::Slash),
            ("`", Key::Backquote),
            (" ", Key::Space),
        ] {
            assert_eq!(bound(t, true, true, false, false), Some(HotkeyBinding { key, modifiers: ca }), "{t:?}");
        }
        for (k, key) in [
            (SlintKey::LeftArrow, Key::ArrowLeft),
            (SlintKey::RightArrow, Key::ArrowRight),
            (SlintKey::UpArrow, Key::ArrowUp),
            (SlintKey::DownArrow, Key::ArrowDown),
            (SlintKey::Tab, Key::Tab),
            (SlintKey::Return, Key::Enter),
            (SlintKey::Backspace, Key::Backspace),
        ] {
            assert_eq!(bound(&text(k), true, true, false, false).map(|b| b.key), Some(key), "{k:?}");
        }
        // Shift changes the text; the key is still the US key under it.
        let shifted = Modifiers { ctrl: true, shift: true, ..Default::default() };
        assert_eq!(bound("!", true, false, true, false), Some(HotkeyBinding { key: Key::Digit1, modifiers: shifted }));
        assert_eq!(bound("?", true, false, true, false).map(|b| b.key), Some(Key::Slash));
        assert_eq!(bound("q", false, false, false, true).map(|b| b.modifiers.meta), Some(true));
    }

    #[test]
    fn escape_cancels() {
        assert_eq!(recorded_binding(&text(SlintKey::Escape), false, false, false, false), RecordOutcome::Cancelled);
        assert_eq!(recorded_binding(&text(SlintKey::Escape), true, true, false, false), RecordOutcome::Cancelled);
    }

    #[test]
    fn shift_alone_needs_modifier() {
        assert_eq!(recorded_binding("Q", false, false, true, false), RecordOutcome::NeedsModifier);
        assert_eq!(recorded_binding("q", false, false, false, false), RecordOutcome::NeedsModifier);
    }

    #[test]
    fn option_composed_text_is_rejected_not_bound() {
        assert_eq!(recorded_binding("¨", false, true, false, false), RecordOutcome::UnknownKey);
        assert_eq!(recorded_binding("ๆ", true, false, false, false), RecordOutcome::UnknownKey, "a Thai character");
        assert_eq!(recorded_binding("", true, false, false, false), RecordOutcome::UnknownKey);
    }

    #[test]
    fn text_from_the_current_layout_maps_back_to_its_key() {
        let layout = std::collections::BTreeMap::from([("ี".to_string(), Key::U), ("ๆ".to_string(), Key::Q)]);
        let ca = Modifiers { ctrl: true, alt: true, ..Default::default() };
        assert_eq!(
            recorded_binding_in_layout("ี", true, true, false, false, &layout),
            RecordOutcome::Bound(HotkeyBinding { key: Key::U, modifiers: ca })
        );
        assert_eq!(recorded_binding_in_layout("u", true, true, false, false, &layout), recorded_binding("u", true, true, false, false));
        assert_eq!(recorded_binding_in_layout("¨", true, true, false, false, &layout), RecordOutcome::UnknownKey);
        assert_eq!(recorded_binding_in_layout("ี", false, false, false, false, &layout), RecordOutcome::NeedsModifier);
    }

    #[test]
    fn current_layout_wins_over_us_legends() {
        // Kedmanee types ASCII on keys whose US legend differs.
        let layout = std::collections::BTreeMap::from([("-".to_string(), Key::Backquote), ("/".to_string(), Key::Digit2)]);
        let key = |t| match recorded_binding_in_layout(t, true, true, false, false, &layout) {
            RecordOutcome::Bound(b) => Some(b.key),
            _ => None,
        };
        assert_eq!(key("-"), Some(Key::Backquote));
        assert_eq!(key("/"), Some(Key::Digit2));
        assert_eq!(key("q"), Some(Key::Q), "text the layout doesn't type: US legend");
    }

    #[test]
    fn modifier_presses_are_ignored() {
        for k in [SlintKey::Control, SlintKey::Shift, SlintKey::Alt, SlintKey::Meta, SlintKey::ShiftR, SlintKey::CapsLock] {
            assert_eq!(recorded_binding(&text(k), true, false, false, false), RecordOutcome::ModifierOnly, "{k:?}");
        }
    }

    #[test]
    fn slint_modifiers_swap_on_apple() {
        // Slint reports ⌘ as `control` and ⌃ as `meta` on macOS.
        assert_eq!(real_ctrl_meta(true, false, true), (false, true), "⌘ is meta");
        assert_eq!(real_ctrl_meta(false, true, true), (true, false), "⌃ is ctrl");
        assert_eq!(real_ctrl_meta(true, false, false), (true, false), "Windows: as given");
    }

    #[test]
    fn hints_per_platform() {
        assert_eq!(recorder_hint(&RecordOutcome::NeedsModifier, ModifierStyle::Mac), Some("Hold ⌃, ⌥ or ⌘ with the key"));
        assert_eq!(
            recorder_hint(&RecordOutcome::NeedsModifier, ModifierStyle::Windows),
            Some("Hold Ctrl, Alt or Windows with the key")
        );
        for style in [ModifierStyle::Mac, ModifierStyle::Windows] {
            assert_eq!(
                recorder_hint(&RecordOutcome::UnknownKey, style),
                Some("Use a letter, digit, punctuation or arrow key")
            );
            assert_eq!(recorder_hint(&RecordOutcome::Cancelled, style), None);
            assert_eq!(recorder_hint(&RecordOutcome::ModifierOnly, style), None);
        }
    }
}
