//! Tests for `App` against the fake platform. Behaviour follows Swift's
//! `AppController`.

use tkv_core::compatibility::KEY_PRESSES_NOT_ALLOWED_LINE;
use tkv_core::{DisplayMode, Geometry, Key, KeyState, Preferences};
use tkv_platform::{KeyEvent, PlatformEvent};

use crate::app::{App, Effect, Event, MenuCommand};
use crate::fake::{fake_platform, source, FakeState, Shared, ABC, THAI, THAI2};

pub fn start_with(state: FakeState, prefs: Preferences) -> (App, Shared, Vec<Effect>) {
    let (platform, shared) = fake_platform(state);
    let (app, effects) = App::new(platform, prefs, None, Geometry::macbook_ansi());
    (app, shared, effects)
}

pub fn start_on(id: &str) -> (App, Shared, Vec<Effect>) {
    start_with(FakeState { current: source(id), ..FakeState::default() }, Preferences::default())
}

pub fn switch_to(app: &mut App, shared: &Shared, id: &str) -> Vec<Effect> {
    shared.borrow_mut().current = source(id);
    app.handle(Event::Platform(PlatformEvent::InputSourceChanged))
}

pub fn key(app: &mut App, event: KeyEvent) -> Vec<Effect> {
    app.handle(Event::Platform(PlatformEvent::Key(event)))
}

fn menu(app: &mut App, command: MenuCommand) -> Vec<Effect> {
    app.handle(Event::Menu(command))
}

fn visible(shared: &Shared) -> bool {
    shared.borrow().visible
}

fn presents(shared: &Shared) -> usize {
    shared.borrow().presents
}

fn drawn(app: &App, key: Key) -> String {
    app.drawn_labels().map(|l| l.label(key, KeyState::Plain).to_string()).unwrap_or_default()
}

fn timer(effects: &[Effect]) -> Option<bool> {
    effects.iter().find_map(|e| match e {
        Effect::ReconcileTimer(on) => Some(*on),
        _ => None,
    })
}

fn tray(effects: &[Effect]) -> Option<(bool, Vec<(String, bool)>)> {
    effects.iter().rev().find_map(|e| match e {
        Effect::UpdateTray { shown, items } => Some((*shown, items.clone())),
        _ => None,
    })
}

#[test]
fn starts_shown_on_thai_hidden_otherwise() {
    let (_app, shared, _) = start_on(THAI);
    assert!(visible(&shared));
    assert!(presents(&shared) >= 1);
    assert!(shared.borrow().started, "key monitor started");

    let (_app, shared, _) = start_on(ABC);
    assert!(!visible(&shared));
    assert_eq!(presents(&shared), 0, "nothing drawn while hidden");
}

#[test]
fn source_change_follows_thai() {
    let (mut app, shared, _) = start_on(ABC);
    switch_to(&mut app, &shared, THAI);
    assert!(visible(&shared));
    assert_eq!(drawn(&app, Key::Q), "th.kedmanee:Q:Plain");
    switch_to(&mut app, &shared, ABC);
    assert!(!visible(&shared));
}

#[test]
fn user_hide_lasts_until_source_change() {
    let (mut app, shared, _) = start_on(THAI);
    menu(&mut app, MenuCommand::ToggleShow);
    assert!(!visible(&shared));
    key(&mut app, KeyEvent::Down(Key::Q));
    key(&mut app, KeyEvent::Up(Key::Q));
    assert!(!visible(&shared), "typing doesn't bring it back");
    switch_to(&mut app, &shared, THAI2);
    assert!(visible(&shared), "any source change clears the hide");
}

#[test]
fn toggle_show_outside_thai_selects_last_thai_source() {
    let (mut app, shared, _) = start_on(THAI2);
    switch_to(&mut app, &shared, ABC);
    shared.borrow_mut().flags = (false, true); // Caps Lock on
    key(&mut app, KeyEvent::Flags { shift: false, caps_lock: true });
    menu(&mut app, MenuCommand::ToggleShow);
    assert_eq!(shared.borrow().selected, vec![THAI2.to_string()]);
    // The system then reports the switch.
    app.handle(Event::Platform(PlatformEvent::InputSourceChanged));
    assert!(visible(&shared), "stays shown through the switch, even with Caps Lock on");
}

#[test]
fn toggle_show_with_no_thai_source_shows_last_thai_labels() {
    let (mut app, shared, _) = start_on(THAI);
    shared.borrow_mut().enabled = vec![source(ABC)];
    switch_to(&mut app, &shared, ABC);
    menu(&mut app, MenuCommand::ToggleShow);
    assert!(visible(&shared));
    assert!(shared.borrow().selected.is_empty());
    assert_eq!(drawn(&app, Key::Q), "th.kedmanee:Q:Plain");
}

#[test]
fn before_any_thai_seen_uses_fallback_thai_labels() {
    let (mut app, shared, _) =
        start_with(FakeState { enabled: vec![source(ABC)], ..FakeState::default() }, Preferences::default());
    menu(&mut app, MenuCommand::ToggleShow);
    assert!(visible(&shared));
    assert_eq!(drawn(&app, Key::Q), "th.builtin:Q:Plain");
}

#[test]
fn caps_hides_by_default() {
    let (mut app, shared, _) = start_on(THAI);
    key(&mut app, KeyEvent::Flags { shift: false, caps_lock: true });
    assert!(!visible(&shared));
    key(&mut app, KeyEvent::Flags { shift: false, caps_lock: false });
    assert!(visible(&shared));
}

#[test]
fn caps_shows_output_when_setting_on() {
    let prefs = Preferences { show_caps_output: true, ..Preferences::default() };
    let (mut app, shared, _) = start_with(FakeState { current: source(THAI), ..FakeState::default() }, prefs);
    key(&mut app, KeyEvent::Flags { shift: false, caps_lock: true });
    assert!(visible(&shared));
    assert_eq!(app.mode(), DisplayMode::CapsOutput(KeyState::Caps));
}

#[test]
fn shown_by_user_during_caps_draws_plain_thai() {
    let (mut app, shared, _) =
        start_with(FakeState { current: source(THAI), flags: (false, true), ..FakeState::default() }, Preferences::default());
    assert!(!visible(&shared), "Caps Lock hides it at start");
    menu(&mut app, MenuCommand::ToggleShow);
    assert!(visible(&shared));
    assert_eq!(app.mode(), DisplayMode::Thai(KeyState::Plain));
}

#[test]
fn key_down_up_lights_and_redraws() {
    let (mut app, shared, _) = start_on(THAI);
    let before = presents(&shared);
    key(&mut app, KeyEvent::Down(Key::Q));
    assert!(app.pressed().keys().contains(&Key::Q));
    assert_eq!(presents(&shared), before + 1);
    key(&mut app, KeyEvent::Up(Key::Q));
    assert!(app.pressed().keys().is_empty());
    assert_eq!(presents(&shared), before + 2);
}

#[test]
fn reconcile_timer_runs_only_while_needed() {
    let (mut app, _shared, _) = start_on(THAI);
    assert_eq!(timer(&key(&mut app, KeyEvent::Down(Key::Q))), Some(true));
    assert_eq!(timer(&key(&mut app, KeyEvent::Down(Key::W))), None, "already running");
    assert_eq!(timer(&key(&mut app, KeyEvent::Up(Key::Q))), None);
    assert_eq!(timer(&key(&mut app, KeyEvent::Up(Key::W))), Some(false));
}

#[test]
fn reconcile_drops_keys_system_reports_up() {
    let (mut app, shared, _) = start_on(THAI);
    shared.borrow_mut().down.insert(Key::Q);
    key(&mut app, KeyEvent::Down(Key::Q));
    key(&mut app, KeyEvent::Down(Key::W)); // its key-up will be missed
    let before = presents(&shared);
    let effects = app.handle(Event::ReconcileTick);
    assert_eq!(app.pressed().keys().iter().copied().collect::<Vec<_>>(), vec![Key::Q]);
    assert_eq!(presents(&shared), before + 1);
    assert_eq!(timer(&effects), None);
    shared.borrow_mut().down.clear();
    assert_eq!(timer(&app.handle(Event::ReconcileTick)), Some(false));
}

#[test]
fn monitor_running_change_clears_keys_and_resyncs_flags() {
    let (mut app, shared, _) = start_on(THAI);
    key(&mut app, KeyEvent::Down(Key::Q));
    shared.borrow_mut().flags = (true, false);
    app.handle(Event::Platform(PlatformEvent::KeyMonitorRunningChanged));
    assert!(app.pressed().keys().is_empty());
    assert!(app.pressed().shift());
    assert_eq!(app.mode(), DisplayMode::Thai(KeyState::Shift));
}

#[test]
fn reappearing_clears_held_keys() {
    let (mut app, shared, _) = start_on(THAI);
    menu(&mut app, MenuCommand::ToggleShow);
    key(&mut app, KeyEvent::Down(Key::Q)); // seen while hidden; its key-up is never seen
    menu(&mut app, MenuCommand::ToggleShow);
    assert!(visible(&shared));
    assert!(app.pressed().keys().is_empty());
}

#[test]
fn identical_state_does_not_redraw() {
    let (mut app, shared, _) = start_on(THAI);
    key(&mut app, KeyEvent::Down(Key::Q));
    let after_first = presents(&shared);
    key(&mut app, KeyEvent::Down(Key::Q));
    key(&mut app, KeyEvent::Flags { shift: false, caps_lock: false });
    assert_eq!(presents(&shared), after_first);
}

#[test]
fn tray_reflects_shown_and_action_items() {
    let (mut app, shared, effects) = start_on(THAI);
    assert_eq!(tray(&effects), Some((true, vec![])));
    assert_eq!(tray(&key(&mut app, KeyEvent::Down(Key::Q))), None, "unchanged menu isn't rebuilt");

    shared.borrow_mut().allowed = false;
    let effects = app.handle(Event::Platform(PlatformEvent::KeyMonitorRunningChanged));
    let (shown, items) = tray(&effects).expect("menu rebuilt");
    assert!(shown);
    assert!(items.contains(&(KEY_PRESSES_NOT_ALLOWED_LINE.to_string(), true)), "{items:?}");

    let index = items.iter().position(|(t, _)| t == KEY_PRESSES_NOT_ALLOWED_LINE).unwrap();
    menu(&mut app, MenuCommand::ActionItem(index));
    assert_eq!(shared.borrow().opened_links, vec![KEY_PRESSES_NOT_ALLOWED_LINE.to_string()]);

    assert_eq!(tray(&menu(&mut app, MenuCommand::ToggleShow)).map(|t| t.0), Some(false));
}

#[test]
fn menu_quit_and_settings_emit_effects() {
    let (mut app, _shared, _) = start_on(THAI);
    assert!(menu(&mut app, MenuCommand::Quit).contains(&Effect::Quit));
    assert!(menu(&mut app, MenuCommand::Settings).contains(&Effect::OpenSettings));
}

// MARK: Task 5 — frame, hotkey actions, hover ×, Settings

mod frame_and_settings {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tkv_core::placement::{default_frame, resized_by_step, resized_to_width, snapped};
    use tkv_core::{
        default_hotkeys, DisplayMode, Geometry, HotkeyAction, HotkeyBinding, Key, KeyState, Modifiers, Preferences,
        Rect, ScreenInfo, SnapTarget,
    };
    use tkv_platform::{KeyEvent, PlatformEvent};

    use super::{key, start_with, switch_to};
    use crate::app::{App, Effect, Event, SettingsChange};
    use crate::fake::{fake_platform, source, FakeState, Shared, ABC, MAIN, THAI};

    fn aspect() -> f64 {
        tkv_render::aspect(&Geometry::macbook_ansi())
    }

    fn temp_prefs() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir()
            .join(format!("tkv-app-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    /// Starts with prefs saved at a temp path; returns that path too.
    fn start_saving(state: FakeState, prefs: Preferences) -> (App, Shared, PathBuf) {
        let path = temp_prefs();
        let (platform, shared) = fake_platform(state);
        let (app, _) = App::new(platform, prefs, Some(path.clone()), Geometry::macbook_ansi());
        (app, shared, path)
    }

    fn on(id: &str) -> FakeState {
        FakeState { current: source(id), ..FakeState::default() }
    }

    fn frame(shared: &Shared) -> Rect {
        shared.borrow().frame
    }

    fn near(a: Rect, b: Rect) -> bool {
        (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.w - b.w).abs() < 0.01 && (a.h - b.h).abs() < 0.01
    }

    fn inside(outer: Rect, r: Rect) -> bool {
        r.x >= outer.x - 0.01 && r.y >= outer.y - 0.01 && r.max_x() <= outer.max_x() + 0.01 && r.max_y() <= outer.max_y() + 0.01
    }

    fn settings(app: &mut App, change: SettingsChange) -> Vec<Effect> {
        app.handle(Event::Settings(change))
    }

    fn presents(shared: &Shared) -> usize {
        shared.borrow().presents
    }

    #[test]
    fn no_saved_frame_uses_default_frame() {
        let (_app, shared, _) = start_with(on(THAI), Preferences::default());
        assert!(near(frame(&shared), default_frame(MAIN.visible, aspect())));
    }

    #[test]
    fn saved_frame_restored_with_todays_aspect() {
        let saved = Rect::new(100.0, 200.0, 800.0, 100.0); // height from an older aspect
        let prefs = Preferences { frame: Some(saved), ..Preferences::default() };
        let (_app, shared, _) = start_with(on(THAI), prefs);
        assert!(near(frame(&shared), resized_to_width(saved, 800.0, aspect(), MAIN.visible)));
        assert!((frame(&shared).w / frame(&shared).h - aspect()).abs() < 0.01);
    }

    #[test]
    fn restore_frame_from_missing_screen_lands_on_main() {
        let saved = Rect::new(3000.0, 400.0, 800.0, 800.0 / aspect()); // on a screen now unplugged
        let prefs = Preferences { frame: Some(saved), ..Preferences::default() };
        let (_app, shared, _) = start_with(on(THAI), prefs);
        let f = frame(&shared);
        assert!(inside(MAIN.visible, f), "{f:?}");
        assert!((f.w - 800.0).abs() < 0.01, "width kept where it fits");
    }

    #[test]
    fn screens_changed_restores_frame() {
        let saved = Rect::new(900.0, 600.0, 500.0, 500.0 / aspect());
        let prefs = Preferences { frame: Some(saved), ..Preferences::default() };
        let (mut app, shared, _) = start_with(on(THAI), prefs);
        let small = ScreenInfo { frame: Rect::new(0.0, 0.0, 1024.0, 640.0), visible: Rect::new(0.0, 25.0, 1024.0, 615.0) };
        shared.borrow_mut().screens = vec![small];
        app.handle(Event::Platform(PlatformEvent::ScreensChanged));
        assert!(inside(small.visible, frame(&shared)), "{:?}", frame(&shared));
    }

    #[test]
    fn user_move_saves_frame() {
        let (mut app, shared, path) = start_saving(on(THAI), Preferences::default());
        let moved = Rect::new(50.0, 60.0, 700.0, 700.0 / aspect());
        shared.borrow_mut().frame = moved;
        app.handle(Event::Platform(PlatformEvent::FrameChangedByUser(moved)));
        assert_eq!(Preferences::load(&path).frame, Some(moved));
        assert_eq!(shared.borrow().last_present.0, 700, "redrawn at the new size");
    }

    #[test]
    fn snap_hotkey_moves_within_current_screen_and_saves() {
        let (mut app, shared, path) = start_saving(on(THAI), Preferences::default());
        let before = frame(&shared);
        app.handle(Event::Hotkey(HotkeyAction::SnapTopLeft));
        let expected = snapped(before, SnapTarget::TopLeft, MAIN.visible);
        assert!(near(frame(&shared), expected));
        assert_eq!(Preferences::load(&path).frame, Some(frame(&shared)));
    }

    #[test]
    fn bigger_smaller_resize_by_step() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        let before = frame(&shared);
        app.handle(Event::Hotkey(HotkeyAction::Bigger));
        assert!(near(frame(&shared), resized_by_step(before, 1, aspect(), MAIN.visible)));
        let mid = frame(&shared);
        app.handle(Event::Hotkey(HotkeyAction::Smaller));
        assert!(near(frame(&shared), resized_by_step(mid, -1, aspect(), MAIN.visible)));
    }

    #[test]
    fn size_change_while_hidden_moves_and_saves_frame() {
        let (mut app, shared, path) = start_saving(on(ABC), Preferences::default());
        assert!(!shared.borrow().visible);
        let before = frame(&shared);
        settings(&mut app, SettingsChange::SizePercent(50.0));
        assert!(near(frame(&shared), resized_to_width(before, MAIN.visible.w * 0.5, aspect(), MAIN.visible)));
        assert_eq!(Preferences::load(&path).frame, Some(frame(&shared)));
        app.handle(Event::Hotkey(HotkeyAction::SnapTop));
        assert!(near(Preferences::load(&path).frame.unwrap(), frame(&shared)), "hotkeys move it while hidden too");
    }

    #[test]
    fn size_percent_clamped_25_to_100() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        let before = frame(&shared);
        settings(&mut app, SettingsChange::SizePercent(10.0));
        assert!(near(frame(&shared), resized_to_width(before, MAIN.visible.w * 0.25, aspect(), MAIN.visible)));
        let small = frame(&shared);
        settings(&mut app, SettingsChange::SizePercent(150.0));
        assert!(near(frame(&shared), resized_to_width(small, MAIN.visible.w, aspect(), MAIN.visible)));
        assert!(app.settings_snapshot().size_percent <= 100.0 + 1e-9);
    }

    #[test]
    fn opacity_applies_and_clamps() {
        let (mut app, shared, path) = start_saving(on(THAI), Preferences::default());
        assert!((shared.borrow().opacity - 0.9).abs() < 1e-9, "default applied at start");
        settings(&mut app, SettingsChange::Opacity(0.05));
        assert!((shared.borrow().opacity - 0.2).abs() < 1e-9);
        assert!((Preferences::load(&path).opacity - 0.2).abs() < 1e-9);
        assert!((app.settings_snapshot().opacity_percent - 20.0).abs() < 1e-9);
    }

    #[test]
    fn font_change_redraws_with_new_font() {
        let (mut app, shared, path) = start_saving(on(THAI), Preferences::default());
        let before = presents(&shared);
        settings(&mut app, SettingsChange::Font(Some("Noto Sans Thai".into())));
        assert_eq!(presents(&shared), before + 1);
        assert_eq!(app.settings_snapshot().font_family.as_deref(), Some("Noto Sans Thai"));
        assert_eq!(Preferences::load(&path).font_family.as_deref(), Some("Noto Sans Thai"));
        assert_eq!(app.settings_snapshot().families, vec!["Noto Sans Thai".to_string()]);
    }

    #[test]
    fn missing_saved_font_falls_back_to_system_thai() {
        let prefs = Preferences { font_family: Some("Uninstalled Font".into()), ..Preferences::default() };
        let (app, shared, _) = start_with(on(THAI), prefs);
        assert!(shared.borrow().visible && shared.borrow().presents >= 1);
        assert_eq!(app.settings_snapshot().font_family, None, "Settings shows System Thai");
    }

    #[test]
    fn show_caps_toggle_recomputes_mode() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        shared.borrow_mut().flags = (false, true); // the system agrees Caps Lock is on
        key(&mut app, KeyEvent::Flags { shift: false, caps_lock: true });
        assert!(!shared.borrow().visible);
        settings(&mut app, SettingsChange::ShowCapsOutput(true));
        assert!(shared.borrow().visible);
        assert_eq!(app.mode(), DisplayMode::CapsOutput(KeyState::Caps));
        assert!(app.settings_snapshot().show_caps_output);
    }

    #[test]
    fn start_at_login_error_reaches_snapshot() {
        let state = FakeState { login_result: Err("nope".into()), ..on(THAI) };
        let (mut app, shared, _) = start_with(state, Preferences::default());
        settings(&mut app, SettingsChange::StartAtLogin(false));
        let snap = app.settings_snapshot();
        assert!(!snap.start_at_login);
        assert_eq!(snap.start_at_login_error.as_deref(), Some("nope"));
        shared.borrow_mut().login_result = Ok(());
        settings(&mut app, SettingsChange::StartAtLogin(true));
        assert_eq!(app.settings_snapshot().start_at_login_error, None);
        assert_eq!(shared.borrow().login_calls, vec![false, true]);
    }

    #[test]
    fn new_registers_saved_hotkeys() {
        let (platform, _shared) = fake_platform(on(THAI));
        let (_app, effects) = App::new(platform, Preferences::default(), None, Geometry::macbook_ansi());
        assert!(effects.contains(&Effect::RegisterHotkeys(default_hotkeys())));
    }

    #[test]
    fn hotkey_change_emits_register_and_saves() {
        let (mut app, _shared, path) = start_saving(on(THAI), Preferences::default());
        let mut map: BTreeMap<HotkeyAction, HotkeyBinding> = default_hotkeys();
        let custom = HotkeyBinding { key: Key::B, modifiers: Modifiers { ctrl: true, meta: true, ..Modifiers::default() } };
        map.insert(HotkeyAction::Bigger, custom);
        let effects = settings(&mut app, SettingsChange::Hotkeys(map.clone()));
        assert!(effects.contains(&Effect::RegisterHotkeys(map.clone())));
        assert_eq!(Preferences::load(&path).hotkeys[&HotkeyAction::Bigger], custom);
        assert_eq!(app.settings_snapshot().hotkeys, map);
    }

    #[test]
    fn reset_hotkeys_restores_defaults() {
        let mut prefs = Preferences::default();
        prefs.hotkeys.insert(HotkeyAction::Bigger, HotkeyBinding { key: Key::B, modifiers: Modifiers::default() });
        let (mut app, _shared, _) = start_with(on(THAI), prefs);
        let effects = settings(&mut app, SettingsChange::ResetHotkeys);
        assert!(effects.contains(&Effect::RegisterHotkeys(default_hotkeys())));
        assert_eq!(app.settings_snapshot().hotkeys, default_hotkeys());
    }

    #[test]
    fn failed_hotkeys_reach_compatibility_and_settings() {
        let (mut app, _shared, _) = start_with(on(THAI), Preferences::default());
        let failed: BTreeSet<HotkeyAction> = [HotkeyAction::Bigger].into();
        let effects = app.handle(Event::HotkeysRegistered(failed.clone()));
        assert!(effects.contains(&Effect::RefreshSettings));
        let snap = app.settings_snapshot();
        assert_eq!(snap.failed_hotkeys, failed);
        assert!(
            snap.compatibility_lines.iter().any(|l| l.contains(HotkeyAction::Bigger.title())),
            "{:?}",
            snap.compatibility_lines
        );
    }

    fn close_hides(effects: &[Effect]) -> Option<u64> {
        effects.iter().find_map(|e| match e {
            Effect::ScheduleCloseHide(n) => Some(*n),
            _ => None,
        })
    }

    #[test]
    fn pointer_leave_hides_close_after_elapsed() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        let p0 = presents(&shared);
        app.handle(Event::Platform(PlatformEvent::PointerInside(true)));
        assert_eq!(presents(&shared), p0 + 1, "× drawn at once");
        let n = close_hides(&app.handle(Event::Platform(PlatformEvent::PointerInside(false)))).expect("scheduled");
        assert_eq!(presents(&shared), p0 + 1, "× stays until the delay ends");
        app.handle(Event::CloseHideElapsed(n));
        assert_eq!(presents(&shared), p0 + 2, "× gone");
    }

    #[test]
    fn stale_close_hide_ignored() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        app.handle(Event::Platform(PlatformEvent::PointerInside(true)));
        let n = close_hides(&app.handle(Event::Platform(PlatformEvent::PointerInside(false)))).unwrap();
        app.handle(Event::Platform(PlatformEvent::PointerInside(true)));
        let p = presents(&shared);
        app.handle(Event::CloseHideElapsed(n));
        assert_eq!(presents(&shared), p, "pointer came back: × stays");
    }

    #[test]
    fn close_click_hides_until_source_change() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        app.handle(Event::Platform(PlatformEvent::CloseClicked));
        assert!(!shared.borrow().visible);
        switch_to(&mut app, &shared, THAI);
        assert!(shared.borrow().visible);
    }

    #[test]
    fn close_region_follows_frame() {
        let (mut app, shared, _) = start_with(on(THAI), Preferences::default());
        let expect = |shared: &Shared| {
            let f = shared.borrow().frame;
            let r = tkv_render::close_button_rect(&Geometry::macbook_ansi(), f.w.round() as u32);
            Rect::new(r.x() as f64, r.y() as f64, r.width() as f64, r.height() as f64)
        };
        assert!(near(shared.borrow().close_region.unwrap(), expect(&shared)));
        app.handle(Event::Hotkey(HotkeyAction::Bigger));
        assert!(near(shared.borrow().close_region.unwrap(), expect(&shared)));
    }
}

/// `--preview-mode`/`--font` without `--snapshot`: as Swift's `startPreview`.
mod preview {
    use super::*;
    use crate::fake::FALLBACK;

    fn preview_on(id: &str, mode: DisplayMode, shift_held: bool) -> (App, Shared, Vec<Effect>) {
        let (mut app, shared, _) = start_on(id);
        let effects = app.start_preview(mode, shift_held, None);
        (app, shared, effects)
    }

    #[test]
    fn preview_draws_builtin_thai_in_fixed_mode() {
        let (app, shared, effects) = preview_on(ABC, DisplayMode::Thai(KeyState::Shift), true);
        assert!(visible(&shared), "shown even though the source isn't Thai");
        assert_eq!(drawn(&app, Key::Q), format!("{FALLBACK}:Q:Plain"));
        assert_eq!(app.mode(), DisplayMode::Thai(KeyState::Shift));
        assert_eq!(tray(&effects), Some((true, vec![])), "no action items in preview");
    }

    #[test]
    fn preview_ignores_source_changes_and_keys() {
        let (mut app, shared, _) = preview_on(THAI, DisplayMode::CapsOutput(KeyState::Caps), false);
        switch_to(&mut app, &shared, ABC);
        assert!(visible(&shared));
        assert_eq!(drawn(&app, Key::Q), format!("{FALLBACK}:Q:Plain"));
        key(&mut app, KeyEvent::Flags { shift: true, caps_lock: false });
        key(&mut app, KeyEvent::Down(Key::Q));
        assert_eq!(app.mode(), DisplayMode::CapsOutput(KeyState::Caps));
        assert!(app.pressed().keys().is_empty());
    }

    #[test]
    fn preview_toggle_hides_and_shows_without_switching_source() {
        let (mut app, shared, _) = preview_on(ABC, DisplayMode::Thai(KeyState::Plain), false);
        menu(&mut app, MenuCommand::ToggleShow);
        assert!(!visible(&shared));
        menu(&mut app, MenuCommand::ToggleShow);
        assert!(visible(&shared));
        assert!(shared.borrow().selected.is_empty(), "preview never selects a source");
    }
}

#[test]
fn timer_ticks_reach_the_platform() {
    let (mut app, shared, _) = start_on(THAI);
    app.handle(Event::PollTick);
    app.handle(Event::MonitorTick);
    app.handle(Event::MonitorTick);
    assert_eq!((shared.borrow().polls, shared.borrow().ticks), (1, 2));
}

#[test]
fn settings_menu_opens_settings_and_activates_the_app() {
    let (mut app, shared, _) = start_on(THAI);
    let effects = menu(&mut app, MenuCommand::Settings);
    assert!(effects.contains(&Effect::OpenSettings));
    assert!(shared.borrow().activated, "Settings comes to the front");
}

#[test]
fn font_sample_is_drawn_with_the_current_fonts() {
    let (app, _, _) = start_on(THAI);
    let sample = app.font_sample(300, 44, 1.0, tiny_skia::Color::WHITE);
    assert_eq!((sample.width(), sample.height()), (300, 44));
    assert!(sample.pixels().iter().any(|p| p.alpha() > 0), "something drawn");
}

#[test]
fn settings_changes_refresh_the_window() {
    use crate::app::SettingsChange;
    let (mut app, _, _) = start_on(THAI);
    for change in [SettingsChange::Opacity(0.5), SettingsChange::StartAtLogin(false), SettingsChange::Font(None)] {
        let effects = app.handle(Event::Settings(change.clone()));
        assert!(effects.contains(&Effect::RefreshSettings), "{change:?}");
    }
}

#[test]
fn settings_snapshot_maps_current_layout_text_to_keys() {
    let (mut app, shared, _) = start_on(THAI);
    let snapshot = app.settings_snapshot();
    assert_eq!(snapshot.layout_keys.get("th.kedmanee:Q:Plain"), Some(&Key::Q));
    assert_eq!(snapshot.layout_keys.get("th.kedmanee:Q:Shift"), Some(&Key::Q));
    switch_to(&mut app, &shared, ABC);
    assert_eq!(app.settings_snapshot().layout_keys.get("abc:J:Plain"), Some(&Key::J), "follows the current source");
}
