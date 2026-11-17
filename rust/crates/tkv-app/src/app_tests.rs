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
