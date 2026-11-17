# Rust app, Plan 2 of 4: thin Mac layer, app wiring, Settings — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Run the Rust app live on the user's Mac. It needs the keyboard window following the input source and key presses, the tray menu, global hotkeys and a Slint Settings window. It ends at the user's second checkpoint.

**Architecture:**
- A new `tkv-platform` crate holds the platform traits, the events they send and pure helpers, plus a `mac` module (AppKit, Carbon TIS, CoreText, CGEventTap).
- A new `tkv-app` binary holds `App`, a platform-free state machine that ports `AppController`.
  - `App` takes `Event`s and returns `Effect`s.
  - It is tested with fake platforms, then wired to Slint's event loop, `tray-icon` and `global-hotkey` in a thin shell.
- Every platform callback is queued onto the event loop before it reaches `App`, so nothing re-enters `App`.

**Tech Stack:**
- Plan 1's crates.
- `objc2` with `objc2-foundation`, `objc2-app-kit`, `objc2-core-foundation`, `objc2-core-graphics`, `objc2-core-text` and `block2`. Carbon is reached through a small hand-written `extern "C"` block.
- `slint` with `slint-build`, `tray-icon` (re-exports `muda`), `global-hotkey`, `dirs`, `self_cell`.
- Use the latest stable versions at build time.

**Spec:** `docs/superpowers/specs/2026-11-17-rust-cross-platform-design.md`, which covers Architecture, Event loop and UI, Preferences, Preview flags and Order of work step 3. The behaviour reference is the Swift app in `swift/Sources/ThaiKeyboard/`, mainly `AppController.swift`, `KeyEventMonitor.swift`, `KeyboardPanel.swift`, `StatusMenu.swift`, `SettingsView.swift`, `SettingsModel.swift`, `HotkeyRecorder.swift` and `HotkeyCenter.swift`.

**Plan series:**
- Plan 1 (done): core, rendering.
- Plan 2 (this one): Mac layer, app, Settings. Design step 3.
- Plan 3: Windows layer, diagnostics log, CI, release.
- Plan 4: Mac parity. Covers the login item, the `.app` bundle script, first-launch start-at-login, and a side-by-side check against Swift.

## Global Constraints

- The Swift app is unchanged.
- `tkv-core` and `tkv-render` stay OS-free. All OS calls live in `tkv-platform`. `tkv-app` uses only cross-platform crates plus `tkv-platform`.
- Coordinates everywhere outside `tkv-platform::mac` are points, origin top-left, y down. The Mac module flips at its boundary.
- No logging, no network, no keystroke storage. Key events are used only to light keys. The diagnostics log is Plan 3.
- `cargo check --workspace --target x86_64-pc-windows-msvc` and `cargo clippy --workspace --all-targets -- -D warnings` pass at the end of every task.
  - On non-macOS targets, `tkv-app`'s `main` prints `Thai Keyboard Visualiser: the Windows layer arrives in Plan 3.` and exits with code 1.
- The Rust Mac app must not clash with Swift:
  - its own preferences file: `dirs::config_dir()/Thai Keyboard Visualiser/settings.json`;
  - its own `NSUserDefaults` keys, prefixed `local.thaikeyboard.rust.`.
- Window titles:
  - Settings is "Thai Keyboard Visualiser Settings".
  - The tray title is "ก". Menu items are "Show keyboard" / "Hide keyboard", the action items, "Settings…" and "Quit".
- The keyboard window never takes focus.
  - On the Mac it is an `NSPanel` that cannot become key or main.
  - Only Settings activates the app.
- Every commit message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Recording a hotkey with Option held on the Mac** (Ctrl+Option+U). Slint may report the Option-composed text (e.g. "¨") instead of "u". The recorder must never save a binding for a composed character. It shows the hint and keeps recording. Test: Task 11, `option_composed_text_is_rejected_not_bound`.
2. **A saved font family that has since been uninstalled.** The app starts, draws with the system Thai font, and Settings shows "System Thai" selected. Test: Task 5, `missing_saved_font_falls_back_to_system_thai`.
3. **A saved frame on a screen that is no longer connected.** It is restored onto the main screen's visible area, keeping its width where it fits. Test: Task 5, `restore_frame_from_missing_screen_lands_on_main`.
4. **Hotkeys that fail to register** (taken by another app), and re-registering after a change.
   - The failures show in the compatibility lines and Settings rows.
   - Re-registering first unregisters everything from before, so an old chord never still fires.
   - Tests: Task 5, `failed_hotkeys_reach_compatibility_and_settings`; Task 10, `reregister_unregisters_previous`.
5. **Settings changes while the keyboard is hidden.** The size slider and the snap/resize hotkeys move the window's frame and save it even while hidden, as Swift does. Test: Task 5, `size_change_while_hidden_moves_and_saves_frame`.

---

### Task 1: Renderer: cached font faces, face lookup, font sample

**Files:**
- Modify: `rust/crates/tkv-render/src/font.rs`, `rust/crates/tkv-render/Cargo.toml` (add `self_cell`)
- Create: `rust/crates/tkv-render/src/sample.rs`

**Interfaces — Produces:**
```rust
impl FontFace { pub fn face(&self) -> &rustybuzz::Face<'_>; }   // was: returned an owned, re-parsed Face
pub fn face_index_for_postscript(data: &[u8], postscript_name: &str) -> Option<u32>;   // font.rs
pub const SAMPLE_ITEMS: [&str; 7] = ["ก", "ข", "ค", "\u{0E31}", "\u{0E35}", "\u{0E48}", "\u{0E49}"];
pub fn render_font_sample(fonts: &FontSet, width: u32, height: u32, scale: f32, color: tiny_skia::Color) -> tiny_skia::Pixmap;  // sample.rs
pub fn to_straight_rgba(p: &tiny_skia::Pixmap) -> Vec<u8>;      // sample.rs, for Slint images
```

- [ ] **Step 1: Failing tests.**
  - `face_is_parsed_once`: two calls to `face()` on one `FontFace` return the same address (`std::ptr::eq`).
  - `face_index_for_bundled_font_is_zero`: index 0 for the bundled Noto Sans Thai's PostScript name (read it with ttf-parser name ID 6 in the test). `None` for "NoSuchFont".
  - `face_index_in_thonburi_collection`: macOS only. Each face of `/System/Library/Fonts/Supplemental/Thonburi.ttc` is found at its own index.
  - `sample_has_ink_in_every_cell`: the 7 equal-width cells of a 420×44 sample at scale 1 each contain ink.
  - `sample_marks_draw_no_dotted_circle`: the four mark cells have less ink than the ก cell. This catches a ◌ drawn with the mark.
  - `straight_rgba_undoes_premultiply`: a pixel at 50% alpha red becomes (255, 0, 0, 128) within ±1.
- [ ] **Step 2: Run** `cargo test -p tkv-render` → the new tests fail.
- [ ] **Step 3: Implement.**
  - `FontFace` holds `Arc<FaceCell>`, where `self_cell!(struct FaceCell { owner: Vec<u8>, dependent: Face })` and `type Face<'a> = rustybuzz::Face<'a>`.
  - Callers that used `face()` by value now borrow it.
  - The sample draws each item with `draw_label` at 28·scale, centred in its cell, in `color`, on a transparent background.
- [ ] **Step 4: Run** `cargo test --workspace` → PASS, including Plan 1's snapshot tests, which are unchanged.
- [ ] **Step 5: Commit** `feat(rust): cache parsed fonts, font sample, collection face lookup`.

### Task 2: Core additions: hotkey display, screens, saved-frame check

**Files:**
- Modify: `rust/crates/tkv-core/src/{hotkeys.rs,placement.rs,preferences.rs,lib.rs}`

**Interfaces — Produces:**
```rust
pub enum ModifierStyle { Mac, Windows }                                     // hotkeys.rs
impl HotkeyBinding { pub fn display(&self, style: ModifierStyle) -> String; }
pub struct ScreenInfo { pub frame: Rect, pub visible: Rect }               // placement.rs
pub const FALLBACK_VISIBLE: Rect = Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 };
pub fn visible_frame_containing(screens: &[ScreenInfo], frame: Option<Rect>) -> Rect;
```

- [ ] **Step 1: Failing tests.**
  - `mac_display_matches_swift`: Ctrl+Option+← displays `"⌃⌥←"`. Ctrl+Option+Shift+Cmd+U displays `"⌃⌥⇧⌘U"`. Minus displays `"−"` (U+2212). Space displays `"Space"`.
  - `windows_display_uses_words`: Ctrl+Alt+U displays `"Ctrl+Alt+U"`. All four modifiers display in the order `"Ctrl+Alt+Shift+Win+…"`.
  - `visible_frame_for_centre_on_second_screen`: a frame whose centre is on screen 2 gets screen 2's visible frame.
  - `visible_frame_falls_back_to_first_screen`: this covers no frame, and a centre on no screen.
  - `visible_frame_with_no_screens_is_fallback`.
  - `saved_frame_without_positive_size_loads_as_none`: `"frame": {"x":0,"y":0,"w":0,"h":-5}` loads as `None`, and other fields are kept. This is a Plan 1 deferred minor.
- [ ] **Step 2: Run** → fail. **Step 3: Implement.** Key names come from Swift `HotkeyDisplay.names`. Letters use the `us_legend` uppercase. Arrows are ← → ↑ ↓. **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(rust): hotkey display strings, screen lookup, reject empty saved frames`.

### Task 3: `tkv-platform`: traits, events, pure helpers

**Files:**
- Create: `rust/crates/tkv-platform/{Cargo.toml,src/lib.rs,src/events.rs,src/traits.rs,src/mac_keycodes.rs,src/flip.rs}`

**Interfaces — Produces** (all in `tkv_platform`):
```rust
pub enum KeyEvent { Down(Key), Up(Key), Flags { shift: bool, caps_lock: bool } }
pub enum PlatformEvent {
    InputSourceChanged, Key(KeyEvent), KeyMonitorRunningChanged,
    /// Only for moves/resizes the user made; never for `set_frame`.
    FrameChangedByUser(Rect),
    PointerInside(bool), CloseClicked, ScreensChanged,
}
/// Called from any thread; the app queues each event onto its event loop.
pub type EventSink = std::sync::Arc<dyn Fn(PlatformEvent) + Send + Sync>;
pub struct FontFile { pub path: PathBuf, pub index: u32 }

pub trait InputSources {
    fn current(&self) -> InputSourceInfo;
    fn enabled_thai(&self) -> Vec<InputSourceInfo>;
    fn select(&mut self, id: &str) -> bool;
    fn translator(&self, id: &str) -> Option<Box<dyn KeyTranslator>>;
    fn current_translator(&self) -> Option<Box<dyn KeyTranslator>>;
    /// Labels to draw before any Thai source was seen (Mac: "com.apple.keylayout.Thai").
    fn fallback_thai_id(&self) -> Option<String>;
    fn platform_status(&self, key_presses_allowed: bool) -> PlatformStatus;
    /// Called every 250 ms by the app (Windows polls here; Mac does nothing).
    fn poll(&mut self);
}
pub trait KeyMonitor {
    fn start(&mut self);
    /// Called every 2 s by the app (Mac re-checks the tap's health).
    fn tick(&mut self);
    fn key_presses_allowed(&self) -> bool;
    fn is_down(&self, key: Key) -> bool;
    /// (shift, caps_lock) as the system reports them now.
    fn flags(&self) -> (bool, bool);
}
pub trait OverlayWindow {
    fn set_visible(&mut self, visible: bool);
    fn is_visible(&self) -> bool;
    fn frame(&self) -> Rect;
    fn set_frame(&mut self, frame: Rect);
    fn set_aspect(&mut self, aspect: f64);
    fn set_opacity(&mut self, opacity: f64);
    /// Pixels per point on the window's current screen.
    fn scale(&self) -> f64;
    /// Premultiplied RGBA, `width * height * 4` bytes.
    fn present(&mut self, rgba: &[u8], width: u32, height: u32);
    /// The × in points, y down, relative to the window's top-left.
    fn set_close_region(&mut self, region: Rect);
}
pub trait Screens { fn screens(&self) -> Vec<ScreenInfo>; }   // first = main screen
pub trait Fonts {
    fn thai_families(&self) -> Vec<String>;
    fn family_file(&self, family: &str) -> Option<FontFile>;
    fn system_thai(&self) -> FontFile;
}
pub trait LoginItem { fn apply(&mut self, on: bool) -> Result<(), String>; }
pub trait SettingsLinks { fn has_link(&self, action_item: &str) -> bool; fn open(&self, action_item: &str); }
pub trait AppShell { fn become_background_app(&self); fn activate(&self); }
pub struct Platform {
    pub sources: Box<dyn InputSources>, pub keys: Box<dyn KeyMonitor>, pub overlay: Box<dyn OverlayWindow>,
    pub screens: Box<dyn Screens>, pub fonts: Box<dyn Fonts>, pub login: Box<dyn LoginItem>,
    pub links: Box<dyn SettingsLinks>, pub shell: Box<dyn AppShell>,
}
pub fn mac_keycode(key: Key) -> Option<u16>;            // mac_keycodes.rs, compiled on every OS
pub fn key_from_mac_keycode(code: u16) -> Option<Key>;
pub fn flip_y(rect: Rect, primary_height: f64) -> Rect; // flip.rs: AppKit y-up <-> y-down
#[cfg(target_os = "macos")] pub fn mac_platform(sink: EventSink) -> Platform;   // filled in Tasks 6–9
```

- [ ] **Step 1: Failing tests.**
  - `mac_keycodes_round_trip`: every `Key` with a code maps back to itself.
  - `mac_keycodes_cover_macbook_geometry`: every key in `Geometry::macbook_ansi()` except `Fn` has a code.
  - `known_mac_keycodes`: Q=12, A=0, Backquote=50, Space=49, ArrowLeft=123. Use the same numbers as `rust/tools/dump-mac-thai-layout.swift`.
  - `flip_y_round_trips`.
  - `flip_y_known_value`: a rect at y-up y=100, h=50 on a 900-high primary screen becomes y-down y=750.
- [ ] **Step 2: Run** → fail. **Step 3: Implement.** The traits are in this crate. `mac_platform` stays `todo!()` until Task 9. **Step 4: Run** → PASS.
  - Run `cargo check --workspace --target x86_64-pc-windows-msvc` → passes.
- [ ] **Step 5: Commit** `feat(rust): platform traits, events and Mac key codes`.

### Task 4: `App`: live flow (ports `AppController` "Live flow")

**Files:**
- Create: `rust/crates/tkv-app/{Cargo.toml,src/main.rs,src/app.rs,src/fake.rs}` (`fake.rs` is `#[cfg(test)]`)

**Interfaces — Produces:**
```rust
pub enum MenuCommand { ToggleShow, Settings, Quit, ActionItem(usize) }
pub enum SettingsChange { Font(Option<String>), Opacity(f64), SizePercent(f64), ShowCapsOutput(bool),
                          StartAtLogin(bool), Hotkeys(BTreeMap<HotkeyAction, HotkeyBinding>), ResetHotkeys }
pub enum Event { Platform(PlatformEvent), Hotkey(HotkeyAction), Menu(MenuCommand), Settings(SettingsChange),
                 HotkeysRegistered(BTreeSet<HotkeyAction>), ReconcileTick, CloseHideElapsed(u64) }
pub enum Effect { ReconcileTimer(bool), ScheduleCloseHide(u64), UpdateTray { shown: bool, items: Vec<(String, bool)> },
                  RegisterHotkeys(BTreeMap<HotkeyAction, HotkeyBinding>), OpenSettings, RefreshSettings, Quit }
pub struct App { /* owns Platform, Preferences, Geometry, FontSet, state */ }
impl App {
    /// `prefs_path` None = never save (tests).
    pub fn new(platform: Platform, prefs: Preferences, prefs_path: Option<PathBuf>, geometry: Geometry) -> (App, Vec<Effect>);
    pub fn handle(&mut self, event: Event) -> Vec<Effect>;
    pub fn settings_snapshot(&self) -> SettingsSnapshot;   // Task 5
}
```
- `fake.rs` gives `FakePlatform` with shared handles (`Rc<RefCell<…>>`) so tests can set the current source, held keys and flags, and read back overlay calls: visible, frame, present count, last presented size, opacity, and the selected source.
- Fake translators return fixed strings per `Key`.

- [ ] **Step 1: Failing tests** (ported from Swift's behaviour, one per line):
  - `starts_shown_on_thai_hidden_otherwise`.
  - `source_change_follows_thai`.
  - `user_hide_lasts_until_source_change`.
  - `toggle_show_outside_thai_selects_last_thai_source`: the source is selected, and the keyboard stays shown through the following change even with Caps Lock on.
  - `toggle_show_with_no_thai_source_shows_last_thai_labels`.
  - `before_any_thai_seen_uses_fallback_thai_labels`.
  - `caps_hides_by_default`, `caps_shows_output_when_setting_on`.
  - `shown_by_user_during_caps_draws_plain_thai`.
  - `key_down_up_lights_and_redraws`.
  - `reconcile_timer_runs_only_while_needed`: checked via the `ReconcileTimer(true/false)` effects.
  - `reconcile_drops_keys_system_reports_up`.
  - `monitor_running_change_clears_keys_and_resyncs_flags`.
  - `reappearing_clears_held_keys`.
  - `identical_state_does_not_redraw`: repeating `Down(Q)` (an auto-repeat that slipped through) adds no `present`.
  - `tray_reflects_shown_and_action_items`: when shown, the first item is "Hide keyboard". Action items carry `has_link`.
  - `menu_quit_and_settings_emit_effects`.
- [ ] **Step 2: Run** `cargo test -p tkv-app` → fail.
- [ ] **Step 3: Implement** `App`, following `AppController.swift`'s `inputSourceChanged`, `handle`, `toggleShow`, `switchToThaiIfNeeded`, `recompute` and `reconcileWithSystem`.
  - Redraw happens only when the drawn inputs change. Those inputs are labels identity, mode, pressed, shift, `show_close`, the font set, and the pixel width `round(frame.w × scale)`.
  - The renderer is `tkv_render::render`.
  - Fonts: start from `FontSet::bundled()`. Then set `system_thai` from `fonts.system_thai()` and `thai` from `fonts.family_file(pref)`. Latin labels stay on the bundled Noto Sans on every platform (Claude's call: the same look everywhere; Plan 4 can revisit it for Mac parity).
  - `main.rs` is a stub for now.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): app state machine for the live flow`.

### Task 5: `App`: frame, hotkey actions, hover ×, Settings changes

**Files:** Modify `rust/crates/tkv-app/src/app.rs`, `fake.rs`.

**Interfaces — Produces:**
```rust
pub struct SettingsSnapshot {
    pub families: Vec<String>, pub font_family: Option<String>, pub opacity_percent: f64, pub size_percent: f64,
    pub show_caps_output: bool, pub start_at_login: bool, pub start_at_login_error: Option<String>,
    pub hotkeys: BTreeMap<HotkeyAction, HotkeyBinding>, pub failed_hotkeys: BTreeSet<HotkeyAction>,
    pub compatibility_lines: Vec<String>,
}
```
**Close hover:**
- `PointerInside(true)` shows the × at once.
- `PointerInside(false)` returns `ScheduleCloseHide(n)` with a fresh generation n. The shell fires `CloseHideElapsed(n)` after 0.6 s, and a stale n is ignored.
- `CloseClicked` is the same as Swift's `userHide`.

- [ ] **Step 1: Failing tests.**
  - `no_saved_frame_uses_default_frame`.
  - `saved_frame_restored_with_todays_aspect`: this goes through `resized_to_width`, as Swift's `restoreFrame` does.
  - `restore_frame_from_missing_screen_lands_on_main`.
  - `screens_changed_restores_frame`.
  - `user_move_saves_frame`. This test writes prefs to a temp dir and reloads them.
  - `snap_hotkey_moves_within_current_screen_and_saves`.
  - `bigger_smaller_resize_by_step`.
  - `size_change_while_hidden_moves_and_saves_frame`.
  - `size_percent_clamped_25_to_100`.
  - `opacity_applies_and_clamps`.
  - `font_change_redraws_with_new_font`.
  - `missing_saved_font_falls_back_to_system_thai`: the fake `family_file` returns `None`. The snapshot's `font_family` is `None`, and it draws without panicking. The fake fonts point at `tkv-render/fonts/*.ttf`.
  - `show_caps_toggle_recomputes_mode`.
  - `start_at_login_error_reaches_snapshot`.
  - `hotkey_change_emits_register_and_saves`, `reset_hotkeys_restores_defaults`.
  - `failed_hotkeys_reach_compatibility_and_settings`.
  - `pointer_leave_hides_close_after_elapsed`, `stale_close_hide_ignored`, `close_click_hides_until_source_change`.
  - `close_region_follows_frame`: after `set_frame`, the fake gets `close_button_rect` scaled to points.
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement**, following Swift's `performHotkeyAction`, `restoreFrame`, `visibleFrame(containing:)`, `apply*` and `currentSizePercent`.
  - Save prefs after every change with `Preferences::save`, creating the directory first.
  - A save error is ignored silently, as Swift does.
  - `App::new` returns `RegisterHotkeys(prefs.hotkeys)` among its first effects.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): frame, hotkey actions, hover close and settings in the app`.

### Task 6: Mac input sources and key translation

**Files:**
- Create: `rust/crates/tkv-platform/src/mac/{mod.rs,carbon.rs,input_sources.rs}`
- Create: `rust/crates/tkv-platform/tests/mac_system.rs` (`harness = false`, because TIS and AppKit must run on the main thread on current macOS)

**Interfaces — Produces:** `mac::MacInputSources::new(sink: EventSink) -> MacInputSources` (impl `InputSources`).
- It posts `InputSourceChanged` from a `DistributedNotificationCenter` observer for `kTISNotifySelectedKeyboardInputSourceChanged` on the main queue.

- [ ] **Step 1: Failing test** (`mac_system.rs` is a plain `fn main` that runs named checks and exits non-zero on the first failure):
  - `translator_matches_kedmanee_fixture`: for all 47 character keys × 4 states, `translator("com.apple.keylayout.Thai")` equals `tkv_render::fixture::kedmanee()`. This proves the key-code table and the modifier bytes together.
  - `current_source_has_id`.
  - `thai_is_detected_by_language`: the Thai source's `is_thai` is true.
  - `platform_status_is_mac`.
- [ ] **Step 2: Run** `cargo test -p tkv-platform --test mac_system` → fails.
- [ ] **Step 3: Implement.** Port `SystemLayout.swift`:
  - `TISCopyCurrentKeyboardLayoutInputSource`, `TISCreateInputSourceList` filtered to enabled keyboard layouts, `TISSelectInputSource`.
  - The languages property goes through `is_thai_languages`.
  - `UCKeyTranslate` uses `kUCKeyActionDisplay`, `kUCKeyTranslateNoDeadKeysMask` and the modifier bytes `shiftKey>>8` and `alphaLock>>8`. Copy the layout data out, as `CarbonKeyTranslator` does.
  - Keyboard type: `KBGetLayoutType(LMGetKbdType())` gives ANSI, ISO or JIS.
  - Link with `#[link(name = "Carbon", kind = "framework")]`. Each extern has a doc comment naming its header.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): Mac input sources and key translation`.

### Task 7: Mac fonts and screens

**Files:** Create `rust/crates/tkv-platform/src/mac/{fonts.rs,screens.rs}`. Extend `tests/mac_system.rs`.

**Interfaces — Produces:**
- `mac::MacFonts` (impl `Fonts`).
- `mac::MacScreens::new(sink)` (impl `Screens`). It posts `ScreensChanged` on `NSApplicationDidChangeScreenParametersNotification`.

- [ ] **Step 1: Failing checks:**
  - `thai_families_include_thonburi_and_skip_dot_names`.
  - `family_file_for_thonburi_loads_with_thai`: `FontFace::from_file` works and `has_glyphs_for("ก")`.
  - `family_file_unknown_is_none`.
  - `system_thai_loads_with_thai`.
  - `screens_nonempty_with_positive_visible_area`.
  - `main_screen_frame_starts_at_origin`.
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement.**
  - Families: port `FontResolver.thaiCapableFamilies` and `installedFont` (the family name must match exactly).
  - Font file: the `kCTFontURLAttribute` path, with the index from `face_index_for_postscript(data, CTFontCopyPostScriptName)`.
  - System Thai: `CTFontCreateForString(CTFontCreateUIFontForLanguage(system), "ก")`, resolved the same way.
  - Screens: `NSScreen.screens`, with `frame` and `visibleFrame` flipped with `flip_y` against `screens[0].frame.height`.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): Mac fonts and screens`.

### Task 8: Mac key monitor

**Files:** Create `rust/crates/tkv-platform/src/mac/key_monitor.rs`.

**Interfaces — Produces:** `mac::MacKeyMonitor::new(sink) -> MacKeyMonitor` (impl `KeyMonitor`).

- [ ] **Step 1: Failing tests** (unit tests on the pure part):
  - `event_from_keydown_ignores_autorepeat`.
  - `event_from_flags_reads_shift_and_alpha_shift`.
  - `unknown_keycode_is_dropped`.
  - These test `fn key_event(kind: TapKind, keycode: u16, autorepeat: bool, flags: u64) -> Option<KeyEvent>`. `TapKind` is `Down`, `Up` or `Flags`.
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement.** Port `KeyEventMonitor.swift` exactly:
  - a listen-only session tap on its own thread's run loop, re-enabled on `tapDisabledByTimeout` / `tapDisabledByUserInput`;
  - `tick` does Swift's health check and restart;
  - `CGRequestListenEventAccess` is called at most once ever (`NSUserDefaults` key `local.thaikeyboard.rust.didRequestListenEventAccess`);
  - `is_down` is `CGEventSourceKeyState(combinedSessionState, mac_keycode)`;
  - `flags` is `CGEventSourceFlagsState`;
  - the callback only builds a `KeyEvent` and calls the sink. It has no other side effects, and no logging.
  - `KeyMonitorRunningChanged` is sent when the tap starts or dies.
- [ ] **Step 4: Run** → PASS. The live check happens at the checkpoint. **Step 5: Commit** `feat(rust): Mac key monitor`.

### Task 9: Mac keyboard window, app shell, links, login stub

**Files:**
- Create: `rust/crates/tkv-platform/src/mac/{overlay.rs,shell.rs,links.rs,login.rs}`
- Fill in: `mac_platform`

**Interfaces — Produces:** `mac::MacOverlay::new(sink)` (impl `OverlayWindow`), `MacShell`, `MacLinks` and `MacLoginStub`, plus `mac_platform(sink) -> Platform`.

- [ ] **Step 1: Failing test:** `close_hit_test_flips_into_view_space`. The pure `fn in_close_region(point_y_up: (f64, f64), view_height: f64, region: Rect) -> bool` is true for the centre of the region and false outside it.
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement.** Port `KeyboardPanel.swift`:
  - **Panel:** a `define_class!` `NSPanel` subclass with `canBecomeKey`/`canBecomeMain` false. Style mask is borderless, non-activating panel and resizable. Floating level, collection behaviour `canJoinAllSpaces | fullScreenAuxiliary | stationary`, `hidesOnDeactivate` false, clear background, not opaque, `contentAspectRatio`.
  - **Content view:** layer-backed. `present` makes a `CGImage` from the premultiplied RGBA (`kCGImageAlphaPremultipliedLast`, sRGB) and sets the layer's `contents`.
  - **Mouse:** `mouseDown` sends `CloseClicked` inside the close region, otherwise calls `performWindowDragWithEvent`. `acceptsFirstMouse` is true.
  - **Hover:** a tracking area (`mouseEnteredAndExited | activeAlways | inVisibleRect`) sends `PointerInside`.
  - **Delegate:** `windowDidMove` / `windowDidResize` send `FrameChangedByUser`, except while `set_frame` is running (an internal flag).
  - **Opacity:** `alphaValue`. **Scale:** `backingScaleFactor`.
  - **Shell:** `setActivationPolicy(Accessory)` and `activate`.
  - **Links:** `KEY_PRESSES_NOT_ALLOWED_LINE` opens `x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent`.
  - **Login stub:** `apply` returns `Err("Start at login isn't available in this build yet.")`. Plan 4 replaces it.
- [ ] **Step 4: Run** → PASS. **Step 5: Commit** `feat(rust): Mac keyboard window and app shell`.

### Task 10: App shell: event loop, tray, hotkeys, preview flags

**Files:**
- Modify: `rust/crates/tkv-app/src/main.rs`
- Create: `rust/crates/tkv-app/src/{shell.rs,tray.rs,hotkeys.rs,args.rs}`

**Interfaces — Produces:**
```rust
pub fn hotkey_code(key: Key) -> Option<global_hotkey::hotkey::Code>;     // hotkeys.rs
pub struct HotkeyRegistrar { /* GlobalHotKeyManager + id -> action */ }
impl HotkeyRegistrar { pub fn register(&mut self, b: &BTreeMap<HotkeyAction, HotkeyBinding>) -> BTreeSet<HotkeyAction>; }
pub struct Args { pub preview_mode: Option<DisplayMode>, pub shift_held: bool, pub font: Option<String>,
                  pub geometry: Option<String>, pub snapshot: Option<PathBuf>, pub open_settings: bool }
pub fn parse_args(args: &[String]) -> Result<Args, String>;               // args.rs
```

- [ ] **Step 1: Failing tests.**
  - `hotkey_codes_for_all_defaults`.
  - `fn_has_no_hotkey_code`.
  - `modifiers_map_meta_to_super`.
  - `reregister_unregisters_previous`: `HotkeyRegistrar` is generic over a small `trait Registry` so a fake can check that unregister-all comes before register.
  - `args_preview_shift_sets_shift_held`.
  - `args_unknown_geometry_is_error`.
  - `args_none_is_live_mode`.
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement.**
  - **main (macOS):** parse args. With `--snapshot` and without `--open-settings`, render the keyboard to a PNG and exit 0, with no event loop. Labels come from the real built-in Thai layout for `mac`, or the fixture for `pc75` (spec: Preview flags).
  - Otherwise, create the `Rc<RefCell<App>>` with `mac_platform(sink)`.
  - The `sink` and the tray, menu and hotkey handlers all post through `slint::invoke_from_event_loop` into `App::handle`, then run the returned effects.
  - **Timers (`slint::Timer`):** 250 ms `poll`, 2 s `keys.tick`, 250 ms reconcile while on, 0.6 s single-shot close hide.
  - **Startup:** in `slint::Timer::single_shot(Duration::ZERO)` after the loop starts, call `become_background_app`, then create the tray (tray-icon needs a running loop on macOS) and start the key monitor.
  - **Tray:** title "ก" on the Mac. Rebuild the menu only when `UpdateTray` changes.
  - **Preview mode:** fixed mode, no input following, as Swift's `startPreview`.
  - **Quit:** `slint::quit_event_loop`. The loop runs with `slint::run_event_loop_until_quit`.
- [ ] **Step 4: Run** `cargo test --workspace` → PASS.
  - `cargo run -p tkv-app -- --preview-mode shift --snapshot target/review/app-shift.png` writes a PNG matching the Swift preview layout.
- [ ] **Step 5: Commit** `feat(rust): app shell with tray, hotkeys and preview flags`.

### Task 11: Settings window (Slint)

**Files:**
- Create: `rust/crates/tkv-app/ui/settings.slint`, `rust/crates/tkv-app/build.rs`, `rust/crates/tkv-app/src/settings.rs`

**Interfaces — Produces:**
```rust
pub enum RecordOutcome { Bound(HotkeyBinding), Cancelled, NeedsModifier, UnknownKey }
pub fn recorded_binding(text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> RecordOutcome;
pub fn recorder_hint(outcome: &RecordOutcome, style: ModifierStyle) -> Option<&'static str>;
pub struct SettingsWindow { /* slint component handle */ }
impl SettingsWindow { pub fn show(app: &Rc<RefCell<App>>); pub fn refresh(&self, s: &SettingsSnapshot); }
```

- [ ] **Step 1: Failing tests.**
  - `letters_digits_punctuation_and_arrows_map`: compare against `slint::platform::Key` values for arrows, not hard-coded code points.
  - `escape_cancels`.
  - `shift_alone_needs_modifier`.
  - `option_composed_text_is_rejected_not_bound`: "¨" with alt gives `UnknownKey`.
  - `hints_per_platform`:
    - Mac: "Hold ⌃, ⌥ or ⌘ with the key".
    - Windows: "Hold Ctrl, Alt or Windows with the key".
    - Unknown key, either platform: "Use a letter, digit, punctuation or arrow key".
- [ ] **Step 2: Run** → fail.
- [ ] **Step 3: Implement** Swift's `SettingsView` contents, in its order, with every control applying at once through `Event::Settings`:
  - **Font:** a ComboBox, "System Thai" plus families. A sample image from `render_font_sample` at the window's scale, in the palette's foreground colour, via `to_straight_rgba`.
  - **Opacity:** "Opacity: N%", slider 20–100.
  - **Size:** "Size: N% of screen width", slider 25–100.
  - **Caps toggle:** "Show what Caps Lock types instead of hiding".
  - **Start at login:** a toggle, with the error in red underneath.
  - **Hotkeys:** one row per `HotkeyAction::title()`. The button shows the `display(style)` or "Record". While recording, a `FocusScope` takes the keys. A failed row reads "In use by another app — choose another". Then "Reset to defaults".
  - **Compatibility check:** monospaced lines.
  - **Attribution:** an `AboutSlint {}` at the bottom, for the royalty-free licence.
  - The window is 460 wide with scrolling content, titled "Thai Keyboard Visualiser Settings".
  - `OpenSettings` shows it and calls `shell.activate()`. `RefreshSettings` updates it if open.
  - `--open-settings --snapshot <png>` shows it, waits 500 ms, saves `Window::take_snapshot()` as PNG, and quits.
- [ ] **Step 4: Run** `cargo test --workspace` → PASS.
  - `cargo run -p tkv-app -- --open-settings --snapshot target/review/settings.png` → a PNG with every section.
- [ ] **Step 5: Commit** `feat(rust): Slint Settings window`.

### Task 12: Live run and checkpoint

- [ ] **Step 1: Run it:** `cargo run -p tkv-app --release`, with the Swift app quit.
  - The Mac asks for Input Monitoring for the terminal or the binary. Grant it.
- [ ] **Step 2: Self-check every Goal 1 behaviour on this Mac:**
  - shows on Thai, hides on ABC;
  - key and Shift lighting, Caps hiding;
  - × on hover, and hide until the source changes;
  - Show from the tray switching to Thai;
  - each default hotkey;
  - drag and resize without taking focus (type in another app while dragging);
  - every Settings control;
  - restart restores the frame, font and opacity.
  - Fix anything that differs from the Swift app. Each fix gets a failing test first where the code is testable.
- [ ] **Step 3: Render the review set:**
  - `target/review/settings.png`;
  - a screenshot of the live keyboard next to the Swift app's (`swift run ThaiKeyboard --preview-mode plain --snapshot …`).
- [ ] **Step 4: CHECKPOINT — user review.** The user runs the app and reviews the Settings window and the live keyboard. Tell them about:
  - the known Plan 2 limits: start at login is a stub, it isn't an `.app`, and the Dock icon may flash at launch;
  - how to grant Input Monitoring.
  - Wait for approval or changes, and apply them.
- [ ] **Step 5: Commit** any fixes. Run `cargo test --workspace`, clippy and the Windows check one last time.

---

## After this plan

Write Plan 3 from the spec's Windows column, Diagnostics log, Compatibility check on Windows, Testing and Build and release sections. It covers the Windows layer, the diagnostics log, `WINDOWS-CHECKLIST.md`, `rust.yml` and the first `rust-v*` release. Use what the user says at this checkpoint.
