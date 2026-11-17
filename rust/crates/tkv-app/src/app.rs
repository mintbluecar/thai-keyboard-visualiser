//! The app's state, ported from Swift's `AppController`: follows the input
//! source and key presses, and shows, hides and redraws the keyboard.
//! Platform-free: it takes `Event`s and returns `Effect`s for the shell
//! (event loop, tray, hotkeys, Settings) to carry out.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use tkv_core::placement::{default_frame, resized_by_step, resized_to_width, snapped};
use tkv_core::{
    default_hotkeys, display_mode, visible_frame_containing, CompatibilityReport, DisplayMode, Geometry, HotkeyAction,
    HotkeyBinding, Key, KeyState, LabelTable, Preferences, PressedKeys, Rect, SnapTarget, Visibility,
};
use tkv_platform::{KeyEvent, Platform, PlatformEvent};
use tkv_render::{FontFace, FontSet, KeyboardState};

/// A choice from the tray menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuCommand {
    ToggleShow,
    Settings,
    Quit,
    /// The n-th action item in the last `UpdateTray`.
    ActionItem(usize),
}

/// A change made in the Settings window.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsChange {
    Font(Option<String>),
    Opacity(f64),
    SizePercent(f64),
    ShowCapsOutput(bool),
    StartAtLogin(bool),
    Hotkeys(BTreeMap<HotkeyAction, HotkeyBinding>),
    ResetHotkeys,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Platform(PlatformEvent),
    Hotkey(HotkeyAction),
    Menu(MenuCommand),
    Settings(SettingsChange),
    /// The result of `Effect::RegisterHotkeys`: the actions that failed.
    HotkeysRegistered(BTreeSet<HotkeyAction>),
    /// Every 250 ms while `ReconcileTimer(true)`.
    ReconcileTick,
    /// 0.6 s after `ScheduleCloseHide(n)`.
    CloseHideElapsed(u64),
    /// Every 250 ms: lets platforms without change notifications poll.
    PollTick,
    /// Every 2 s: the key monitor checks or restarts itself.
    MonitorTick,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Start (true) or stop (false) the 250 ms `ReconcileTick` timer.
    ReconcileTimer(bool),
    /// Send `CloseHideElapsed(n)` in 0.6 s.
    ScheduleCloseHide(u64),
    /// Rebuild the tray menu. `items` are action items: (title, has a link).
    UpdateTray { shown: bool, items: Vec<(String, bool)> },
    /// Register these global hotkeys (replacing any before), then send `HotkeysRegistered`.
    RegisterHotkeys(BTreeMap<HotkeyAction, HotkeyBinding>),
    OpenSettings,
    /// Settings, if open, should re-read `App::settings_snapshot`.
    RefreshSettings,
    Quit,
}

/// What the Settings window shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsSnapshot {
    pub families: Vec<String>,
    /// `None` = System Thai.
    pub font_family: Option<String>,
    pub opacity_percent: f64,
    /// The window's width as a percentage of its screen's visible width.
    pub size_percent: f64,
    pub show_caps_output: bool,
    pub start_at_login: bool,
    pub start_at_login_error: Option<String>,
    pub hotkeys: BTreeMap<HotkeyAction, HotkeyBinding>,
    pub failed_hotkeys: BTreeSet<HotkeyAction>,
    pub compatibility_lines: Vec<String>,
    /// What each key types in the current source (no Caps, with and without
    /// Shift), so the hotkey recorder can name keys while Thai is on.
    pub layout_keys: BTreeMap<String, Key>,
}

/// Everything that changes the drawing; a redraw happens only when it changes.
#[derive(Clone, Debug, PartialEq)]
struct DrawKey {
    labels: u64,
    fonts: u64,
    mode: DisplayMode,
    pressed: BTreeSet<Key>,
    shift: bool,
    show_close: bool,
    pixel_width: u32,
}

pub struct App {
    platform: Platform,
    prefs: Preferences,
    prefs_path: Option<PathBuf>,
    geometry: Geometry,
    character_keys: Vec<Key>,
    aspect: f64,
    fonts: FontSet,
    fonts_generation: u64,

    /// The current source's labels.
    labels: Option<Rc<LabelTable>>,
    /// The most recent Thai source's labels, drawn when the keyboard is
    /// shown while another source is active.
    thai_labels: Option<Rc<LabelTable>>,
    /// The built-in Thai layout's labels, until a Thai source is seen.
    fallback_labels: Option<Rc<LabelTable>>,
    /// What is drawn, and a counter that changes whenever it does.
    drawn_labels: Option<Rc<LabelTable>>,
    labels_generation: u64,
    last_thai_id: Option<String>,

    visibility: Visibility,
    pressed: PressedKeys,
    /// Show switched the source to Thai: stay shown through the change that
    /// follows, even with Caps Lock on.
    show_after_switch_to_thai: bool,
    mode: DisplayMode,
    show_close: bool,
    close_generation: u64,

    failed_hotkeys: BTreeSet<HotkeyAction>,
    start_at_login_error: Option<String>,
    reconcile_on: bool,
    last_drawn: Option<DrawKey>,
    tray: Option<(bool, Vec<(String, bool)>)>,
    /// Preview: a fixed mode and Shift, no input following, nothing saved.
    preview: Option<(DisplayMode, bool)>,
    effects: Vec<Effect>,
}

impl App {
    /// `prefs_path` None = never save (tests).
    pub fn new(platform: Platform, prefs: Preferences, prefs_path: Option<PathBuf>, geometry: Geometry) -> (App, Vec<Effect>) {
        let aspect = tkv_render::aspect(&geometry);
        let character_keys = geometry.character_keys();
        let mut app = App {
            platform,
            prefs,
            prefs_path,
            geometry,
            character_keys,
            aspect,
            fonts: FontSet::bundled(),
            fonts_generation: 0,
            labels: None,
            thai_labels: None,
            fallback_labels: None,
            drawn_labels: None,
            labels_generation: 0,
            last_thai_id: None,
            visibility: Visibility::new(false),
            pressed: PressedKeys::default(),
            show_after_switch_to_thai: false,
            mode: DisplayMode::Thai(KeyState::Plain),
            show_close: false,
            close_generation: 0,
            failed_hotkeys: BTreeSet::new(),
            start_at_login_error: None,
            reconcile_on: false,
            last_drawn: None,
            tray: None,
            preview: None,
            effects: Vec::new(),
        };
        app.platform.overlay.set_aspect(aspect);
        app.platform.overlay.set_opacity(app.prefs.opacity);
        app.load_fonts();
        app.restore_frame();
        app.effects.push(Effect::RegisterHotkeys(app.prefs.hotkeys.clone()));
        // Caps Lock is latched, so read where it stands now.
        app.sync_flags_from_system();
        app.input_source_changed();
        app.platform.keys.start();
        let effects = std::mem::take(&mut app.effects);
        (app, effects)
    }

    /// Shows the built-in Thai layout in `mode` (with `shift_held` lit),
    /// as Swift's `startPreview`: from here on the input source, key
    /// presses and hotkeys are ignored and nothing is saved. `font`
    /// overrides the saved family for this run only.
    pub fn start_preview(&mut self, mode: DisplayMode, shift_held: bool, font: Option<String>) -> Vec<Effect> {
        self.preview = Some((mode, shift_held));
        if font.is_some() {
            self.prefs.font_family = font;
            self.load_fonts();
        }
        let labels = self.fallback();
        self.set_drawn_labels(labels);
        self.pressed.reset();
        self.visibility.user_show();
        self.recompute();
        std::mem::take(&mut self.effects)
    }

    fn ignored_in_preview(event: &Event) -> bool {
        matches!(
            event,
            Event::Platform(PlatformEvent::InputSourceChanged | PlatformEvent::Key(_) | PlatformEvent::KeyMonitorRunningChanged)
                | Event::Hotkey(_)
                | Event::ReconcileTick
        )
    }

    /// Settings' font sample, drawn with the fonts the keyboard uses.
    pub fn font_sample(&self, width: u32, height: u32, scale: f32, color: tiny_skia::Color) -> tiny_skia::Pixmap {
        tkv_render::render_font_sample(&self.fonts, width, height, scale, color)
    }

    pub fn handle(&mut self, event: Event) -> Vec<Effect> {
        if self.preview.is_some() && Self::ignored_in_preview(&event) {
            return std::mem::take(&mut self.effects);
        }
        match event {
            Event::Platform(PlatformEvent::InputSourceChanged) => self.input_source_changed(),
            Event::Platform(PlatformEvent::Key(key)) => {
                match key {
                    KeyEvent::Down(k) => self.pressed.key_down(k),
                    KeyEvent::Up(k) => self.pressed.key_up(k),
                    KeyEvent::Flags { shift, caps_lock } => self.pressed.flags_changed(shift, caps_lock),
                }
                self.recompute();
            }
            Event::Platform(PlatformEvent::KeyMonitorRunningChanged) => {
                // A dead monitor never delivers its key-ups: trust nothing held.
                self.pressed.reset();
                self.sync_flags_from_system();
                self.recompute();
                self.effects.push(Effect::RefreshSettings);
            }
            Event::Platform(PlatformEvent::FrameChangedByUser(frame)) => {
                self.prefs.frame = Some(frame);
                self.save_prefs();
                self.frame_changed();
            }
            Event::Platform(PlatformEvent::ScreensChanged) => self.restore_frame(),
            Event::Platform(PlatformEvent::PointerInside(true)) => {
                // Shown at once; a pending hide is made stale.
                self.close_generation += 1;
                self.set_show_close(true);
            }
            Event::Platform(PlatformEvent::PointerInside(false)) => {
                self.close_generation += 1;
                self.effects.push(Effect::ScheduleCloseHide(self.close_generation));
            }
            Event::CloseHideElapsed(generation) => {
                if generation == self.close_generation {
                    self.set_show_close(false);
                }
            }
            Event::Platform(PlatformEvent::CloseClicked) => {
                self.visibility.user_hide();
                self.recompute();
            }
            Event::Menu(MenuCommand::ToggleShow) => self.toggle_show(),
            Event::Menu(MenuCommand::Settings) => {
                self.platform.shell.activate();
                self.effects.push(Effect::OpenSettings);
            }
            Event::Menu(MenuCommand::Quit) => self.effects.push(Effect::Quit),
            Event::Menu(MenuCommand::ActionItem(index)) => {
                if let Some((title, true)) = self.tray.as_ref().and_then(|(_, items)| items.get(index)) {
                    self.platform.links.open(title);
                }
            }
            Event::ReconcileTick => self.reconcile_with_system(),
            Event::PollTick => self.platform.sources.poll(),
            Event::MonitorTick => self.platform.keys.tick(),
            Event::Hotkey(action) => self.perform_hotkey_action(action),
            Event::Settings(change) => self.apply_settings(change),
            Event::HotkeysRegistered(failed) => {
                self.failed_hotkeys = failed;
                self.recompute();
                self.effects.push(Effect::RefreshSettings);
            }
        }
        std::mem::take(&mut self.effects)
    }

    pub fn settings_snapshot(&self) -> SettingsSnapshot {
        SettingsSnapshot {
            families: self.platform.fonts.thai_families(),
            // A family no longer installed shows as System Thai, which is what draws.
            font_family: self.prefs.font_family.clone().filter(|_| self.fonts.thai.is_some()),
            opacity_percent: self.prefs.opacity * 100.0,
            size_percent: self.size_percent(),
            show_caps_output: self.prefs.show_caps_output,
            start_at_login: self.prefs.start_at_login,
            start_at_login_error: self.start_at_login_error.clone(),
            hotkeys: self.prefs.hotkeys.clone(),
            failed_hotkeys: self.failed_hotkeys.clone(),
            compatibility_lines: self.compatibility_report().lines(),
            layout_keys: self.layout_keys(),
        }
    }

    fn layout_keys(&self) -> BTreeMap<String, Key> {
        let mut map = BTreeMap::new();
        let Some(labels) = &self.labels else { return map };
        for state in [KeyState::Plain, KeyState::Shift] {
            for &key in &self.character_keys {
                let text = labels.label(key, state);
                if !text.is_empty() {
                    map.entry(text.to_string()).or_insert(key);
                }
            }
        }
        map
    }

    #[cfg(test)]
    pub fn drawn_labels(&self) -> Option<&LabelTable> {
        self.drawn_labels.as_deref()
    }

    #[cfg(test)]
    pub fn mode(&self) -> DisplayMode {
        self.mode
    }

    #[cfg(test)]
    pub fn pressed(&self) -> &PressedKeys {
        &self.pressed
    }

    // MARK: Live flow

    fn table(&self, translator: Option<Box<dyn tkv_core::KeyTranslator>>) -> Option<Rc<LabelTable>> {
        translator.map(|t| Rc::new(LabelTable::new(&*t, &self.character_keys)))
    }

    fn input_source_changed(&mut self) {
        let current = self.platform.sources.current();
        self.labels = self.table(self.platform.sources.current_translator());
        if current.is_thai {
            self.thai_labels = self.labels.clone();
            self.last_thai_id = Some(current.id.clone());
        }
        let drawn = if current.is_thai { self.labels.clone() } else { self.thai_labels.clone().or_else(|| self.fallback()) };
        self.set_drawn_labels(drawn);
        self.visibility.input_source_changed(current.is_thai);
        if self.show_after_switch_to_thai && current.is_thai {
            self.show_after_switch_to_thai = false;
            self.visibility.user_show();
        }
        self.pressed.reset();
        self.recompute();
        self.effects.push(Effect::RefreshSettings);
    }

    /// The built-in Thai layout's labels, made once.
    fn fallback(&mut self) -> Option<Rc<LabelTable>> {
        if self.fallback_labels.is_none() {
            let id = self.platform.sources.fallback_thai_id();
            self.fallback_labels = id.and_then(|id| self.table(self.platform.sources.translator(&id)));
        }
        self.fallback_labels.clone()
    }

    fn set_drawn_labels(&mut self, labels: Option<Rc<LabelTable>>) {
        let same = match (&self.drawn_labels, &labels) {
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.drawn_labels = labels;
            self.labels_generation += 1;
        }
    }

    fn toggle_show(&mut self) {
        if self.platform.overlay.is_visible() {
            self.visibility.user_hide();
        } else {
            self.visibility.user_show();
            if self.preview.is_none() {
                self.switch_to_thai_if_needed();
            }
        }
        self.recompute();
    }

    /// Show while typing in another language switches to Thai (the one used
    /// last, else the first turned on). With none, it still shows, in Thai.
    fn switch_to_thai_if_needed(&mut self) {
        if self.platform.sources.current().is_thai {
            return;
        }
        let enabled = self.platform.sources.enabled_thai();
        if let Some(id) = tkv_core::input_source::thai_source_to_select(self.last_thai_id.as_deref(), &enabled) {
            if self.platform.sources.select(&id) {
                self.show_after_switch_to_thai = true;
            }
        }
    }

    fn current_mode(&self) -> DisplayMode {
        if let Some((mode, _)) = self.preview {
            return mode;
        }
        let caps_changes_output = self.labels.as_ref().is_some_and(|l| l.caps_changes_output);
        display_mode(self.pressed.shift(), self.pressed.caps_lock(), caps_changes_output, self.prefs.show_caps_output)
    }

    /// Shift as drawn: the preview's, else the held state.
    fn shift_drawn(&self) -> bool {
        self.preview.map_or(self.pressed.shift(), |(_, shift)| shift)
    }

    fn sync_flags_from_system(&mut self) {
        let (shift, caps_lock) = self.platform.keys.flags();
        self.pressed.flags_changed(shift, caps_lock);
    }

    /// While anything is held or latched, the system's own key state is
    /// checked: a key-up missed (macOS Secure Input, Windows admin apps)
    /// must not leave a key lit.
    fn reconcile_with_system(&mut self) {
        let before = self.pressed.clone();
        let keys = &self.platform.keys;
        self.pressed.reconcile(|k| keys.is_down(k));
        self.sync_flags_from_system();
        if self.pressed != before {
            self.recompute();
        } else {
            self.update_reconcile_timer();
        }
    }

    fn update_reconcile_timer(&mut self) {
        let needed = self.pressed.needs_reconcile();
        if needed != self.reconcile_on {
            self.reconcile_on = needed;
            self.effects.push(Effect::ReconcileTimer(needed));
        }
    }

    /// Brings the window, its drawing and the tray in line with the state.
    /// Whenever the window (re)appears, held keys are cleared and Shift and
    /// Caps Lock re-read, so nothing stays lit from a press never seen to end.
    fn recompute(&mut self) {
        let mut mode = self.current_mode();
        let mut should_show = self.visibility.is_visible(mode == DisplayMode::HiddenForCaps);
        let is_visible = self.platform.overlay.is_visible();
        if should_show && !is_visible {
            self.pressed.reset();
            self.sync_flags_from_system();
            mode = self.current_mode();
            should_show = self.visibility.is_visible(mode == DisplayMode::HiddenForCaps);
        }
        self.update_reconcile_timer();
        // Shown by the user while Caps Lock would hide it: draw plain Thai.
        if should_show && mode == DisplayMode::HiddenForCaps {
            mode = DisplayMode::Thai(if self.pressed.shift() { KeyState::Shift } else { KeyState::Plain });
        }
        self.mode = mode;

        if should_show {
            self.redraw_if_needed();
            if !is_visible {
                self.platform.overlay.set_visible(true);
            }
        } else if is_visible {
            self.platform.overlay.set_visible(false);
        }
        self.update_tray(should_show);
    }

    fn redraw_if_needed(&mut self) {
        let frame = self.platform.overlay.frame();
        let pixel_width = (frame.w * self.platform.overlay.scale()).round().max(1.0) as u32;
        let key = DrawKey {
            labels: self.labels_generation,
            fonts: self.fonts_generation,
            mode: self.mode,
            pressed: self.pressed.keys().clone(),
            shift: self.shift_drawn(),
            show_close: self.show_close,
            pixel_width,
        };
        if self.last_drawn.as_ref() == Some(&key) {
            return;
        }
        let state = KeyboardState {
            geometry: &self.geometry,
            labels: self.drawn_labels.as_deref(),
            mode: self.mode,
            pressed: self.pressed.keys(),
            shift_held: self.shift_drawn(),
            show_close: self.show_close,
        };
        let pixmap = tkv_render::render(&state, &self.fonts, pixel_width);
        self.platform.overlay.present(pixmap.data(), pixmap.width(), pixmap.height());
        self.last_drawn = Some(key);
    }

    fn compatibility_report(&self) -> CompatibilityReport {
        let allowed = self.platform.keys.key_presses_allowed();
        CompatibilityReport {
            input_source: self.platform.sources.current(),
            platform: self.platform.sources.platform_status(allowed),
            caps_changes_output: self.labels.as_ref().is_some_and(|l| l.caps_changes_output),
            failed_hotkeys: self.failed_hotkeys.clone(),
        }
    }

    /// Rebuilds the tray only when what it shows changed.
    fn update_tray(&mut self, shown: bool) {
        let items: Vec<(String, bool)> = if self.preview.is_some() {
            vec![]
        } else {
            self.tray_items()
        };
        let state = (shown, items);
        if self.tray.as_ref() != Some(&state) {
            self.effects.push(Effect::UpdateTray { shown: state.0, items: state.1.clone() });
            self.tray = Some(state);
        }
    }

    fn tray_items(&self) -> Vec<(String, bool)> {
        self
            .compatibility_report()
            .action_items()
            .into_iter()
            .map(|title| {
                let link = self.platform.links.has_link(&title);
                (title, link)
            })
            .collect()
    }

    // MARK: Fonts and frame

    fn load_fonts(&mut self) {
        let mut fonts = FontSet::bundled();
        let system = self.platform.fonts.system_thai();
        if let Some(face) = FontFace::from_file(&system.path, system.index) {
            fonts.system_thai = face;
        }
        fonts.thai = self
            .prefs
            .font_family
            .as_deref()
            .and_then(|family| self.platform.fonts.family_file(family))
            .and_then(|file| FontFace::from_file(&file.path, file.index));
        self.fonts = fonts;
        self.fonts_generation += 1;
    }

    /// The visible area of the screen the window is on now.
    fn current_visible(&self) -> Rect {
        visible_frame_containing(&self.platform.screens.screens(), Some(self.platform.overlay.frame()))
    }

    /// The saved frame, with its height re-derived from today's aspect and
    /// kept on the screen containing it (else the main screen), or the
    /// default frame. At launch and whenever the screens change.
    fn restore_frame(&mut self) {
        let screens = self.platform.screens.screens();
        let frame = match self.prefs.frame {
            Some(saved) => {
                let visible = visible_frame_containing(&screens, Some(saved));
                resized_to_width(saved, saved.w, self.aspect, visible)
            }
            None => default_frame(visible_frame_containing(&screens, None), self.aspect),
        };
        self.platform.overlay.set_frame(frame);
        self.frame_changed();
    }

    /// Moves the window (shown or hidden) and saves the frame.
    fn move_to(&mut self, frame: Rect) {
        self.platform.overlay.set_frame(frame);
        self.prefs.frame = Some(frame);
        self.save_prefs();
        self.frame_changed();
    }

    /// After any frame change: the × region and the drawing follow the size.
    fn frame_changed(&mut self) {
        let frame = self.platform.overlay.frame();
        let r = tkv_render::close_button_rect(&self.geometry, frame.w.round().max(1.0) as u32);
        self.platform.overlay.set_close_region(Rect::new(r.x() as f64, r.y() as f64, r.width() as f64, r.height() as f64));
        if self.platform.overlay.is_visible() {
            self.redraw_if_needed();
        }
    }

    fn perform_hotkey_action(&mut self, action: HotkeyAction) {
        let frame = self.platform.overlay.frame();
        let visible = self.current_visible();
        let snap = |to| snapped(frame, to, visible);
        let new_frame = match action {
            HotkeyAction::SnapTop => snap(SnapTarget::Top),
            HotkeyAction::SnapBottom => snap(SnapTarget::Bottom),
            HotkeyAction::SnapLeft => snap(SnapTarget::Left),
            HotkeyAction::SnapRight => snap(SnapTarget::Right),
            HotkeyAction::SnapTopLeft => snap(SnapTarget::TopLeft),
            HotkeyAction::SnapTopRight => snap(SnapTarget::TopRight),
            HotkeyAction::SnapBottomLeft => snap(SnapTarget::BottomLeft),
            HotkeyAction::SnapBottomRight => snap(SnapTarget::BottomRight),
            HotkeyAction::Bigger => resized_by_step(frame, 1, self.aspect, visible),
            HotkeyAction::Smaller => resized_by_step(frame, -1, self.aspect, visible),
        };
        self.move_to(new_frame);
    }

    fn size_percent(&self) -> f64 {
        let visible = self.current_visible();
        if visible.w <= 0.0 {
            return 60.0;
        }
        (self.platform.overlay.frame().w / visible.w * 100.0).min(100.0)
    }

    fn set_show_close(&mut self, show: bool) {
        if self.show_close != show {
            self.show_close = show;
            if self.platform.overlay.is_visible() {
                self.redraw_if_needed();
            }
        }
    }

    // MARK: Settings

    fn apply_settings(&mut self, change: SettingsChange) {
        self.effects.push(Effect::RefreshSettings);
        match change {
            SettingsChange::Font(family) => {
                self.prefs.font_family = family;
                self.load_fonts();
                if self.platform.overlay.is_visible() {
                    self.redraw_if_needed();
                }
            }
            SettingsChange::Opacity(opacity) => {
                self.prefs.set_opacity(opacity);
                self.platform.overlay.set_opacity(self.prefs.opacity);
            }
            SettingsChange::SizePercent(percent) => {
                let visible = self.current_visible();
                let width = visible.w * (percent / 100.0).clamp(0.25, 1.0);
                self.move_to(resized_to_width(self.platform.overlay.frame(), width, self.aspect, visible));
                return; // move_to saved
            }
            SettingsChange::ShowCapsOutput(show) => {
                self.prefs.show_caps_output = show;
                self.recompute();
            }
            SettingsChange::StartAtLogin(on) => {
                self.prefs.start_at_login = on;
                self.start_at_login_error = self.platform.login.apply(on).err();
            }
            SettingsChange::Hotkeys(bindings) => {
                self.prefs.hotkeys = bindings;
                self.effects.push(Effect::RegisterHotkeys(self.prefs.hotkeys.clone()));
            }
            SettingsChange::ResetHotkeys => {
                self.prefs.hotkeys = default_hotkeys();
                self.effects.push(Effect::RegisterHotkeys(self.prefs.hotkeys.clone()));
            }
        }
        self.save_prefs();
    }

    /// Saves the preferences; a failed save is ignored, as in the Swift app.
    fn save_prefs(&self) {
        if self.preview.is_some() {
            return;
        }
        if let Some(path) = &self.prefs_path {
            let _ = self.prefs.save(path);
        }
    }
}
