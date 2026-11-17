//! Runs the app: the Slint event loop, its timers, the tray, global
//! hotkeys, and the platform's callbacks, all funnelled into
//! `App::handle` on the main thread. Platform callbacks and handlers from
//! other threads are queued with `slint::invoke_from_event_loop`, so the
//! app is never re-entered.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use slint::{Timer, TimerMode};
use tkv_core::{DisplayMode, Geometry, KeyState, ModifierStyle, Preferences};
use tkv_platform::{EventSink, Platform};
use tray_icon::menu::MenuEvent;

use crate::app::{App, Effect, Event, MenuCommand};
use crate::args::Args;
use crate::hotkeys::HotkeyRegistrar;
use crate::settings::SettingsWindow;
use crate::tray::Tray;

/// Where settings live (spec: Preferences).
pub fn prefs_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("Thai Keyboard Visualiser").join("settings.json"))
}

struct Shell {
    app: App,
    tray: Option<Tray>,
    hotkeys: Option<HotkeyRegistrar>,
    settings: Option<SettingsWindow>,
    style: ModifierStyle,
    reconcile: Timer,
    close_hide: Timer,
    _poll: Timer,
    _monitor: Timer,
}

thread_local! {
    /// The running shell, owned by the main thread.
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Runs `f` on the shell, on the main thread, after whatever is running now.
fn post(f: impl FnOnce(&mut Shell) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        SHELL.with(|cell| {
            if let Some(shell) = cell.borrow_mut().as_mut() {
                f(shell);
            }
        })
    });
}

fn dispatch_later(event: Event) {
    post(move |shell| shell.dispatch(event));
}

impl Shell {
    /// Hands `event` to the app and carries out what it asks for. Follow-up
    /// events (hotkey registration results) are handled in the same pass.
    fn dispatch(&mut self, event: Event) {
        let effects = self.app.handle(event);
        self.run(effects);
    }

    fn run(&mut self, effects: Vec<Effect>) {
        let mut queue: VecDeque<Effect> = effects.into();
        while let Some(effect) = queue.pop_front() {
            match effect {
                Effect::ReconcileTimer(true) => {
                    self.reconcile.start(TimerMode::Repeated, Duration::from_millis(250), || {
                        dispatch_later(Event::ReconcileTick)
                    });
                }
                Effect::ReconcileTimer(false) => self.reconcile.stop(),
                Effect::ScheduleCloseHide(generation) => {
                    self.close_hide.start(TimerMode::SingleShot, Duration::from_millis(600), move || {
                        dispatch_later(Event::CloseHideElapsed(generation))
                    });
                }
                Effect::UpdateTray { shown, items } => {
                    if let Some(tray) = &mut self.tray {
                        tray.update(shown, &items);
                    }
                }
                Effect::RegisterHotkeys(bindings) => {
                    let failed = match &mut self.hotkeys {
                        Some(registrar) => registrar.register(&bindings),
                        None => bindings.keys().copied().collect::<BTreeSet<_>>(),
                    };
                    queue.extend(self.app.handle(Event::HotkeysRegistered(failed)));
                }
                Effect::OpenSettings => self.open_settings(),
                Effect::RefreshSettings => {
                    if self.settings.as_ref().is_some_and(|w| w.is_visible()) {
                        self.refresh_settings();
                    }
                }
                Effect::Quit => {
                    let _ = slint::quit_event_loop();
                }
            }
        }
    }
}

impl Shell {
    fn open_settings(&mut self) {
        if self.settings.is_none() {
            let send: Rc<dyn Fn(Event)> = Rc::new(dispatch_later);
            let redraw: Rc<dyn Fn()> = Rc::new(refresh_settings_later);
            match SettingsWindow::new(send, redraw, self.style) {
                Ok(window) => self.settings = Some(window),
                Err(message) => {
                    eprintln!("Thai Keyboard Visualiser: no Settings window: {message}");
                    return;
                }
            }
        }
        if let Some(window) = &self.settings {
            if let Err(message) = window.show() {
                eprintln!("Thai Keyboard Visualiser: can't show Settings: {message}");
            }
        }
        self.refresh_settings();
        // The scale and palette settle only once the window is on screen.
        Timer::single_shot(Duration::from_millis(100), refresh_settings_later);
    }

    fn refresh_settings(&self) {
        let Some(window) = &self.settings else { return };
        let (width, height, scale, color) = window.sample_spec();
        let sample = self.app.font_sample(width, height, scale, color);
        window.refresh(&self.app.settings_snapshot(), &sample);
    }
}

fn refresh_settings_later() {
    post(|shell| shell.refresh_settings());
}

/// `--open-settings --snapshot <png>`: once Settings has drawn, grow it
/// to show every section, then save it and quit.
fn snapshot_settings_later(out: PathBuf) {
    Timer::single_shot(Duration::from_millis(500), move || {
        post(|shell| {
            if let Some(window) = &shell.settings {
                window.expand_to_content();
            }
            shell.refresh_settings();
        });
        Timer::single_shot(Duration::from_millis(300), move || post(move |shell| {
            let result = shell.settings.as_ref().ok_or("Settings didn't open".to_string()).and_then(|w| w.save_snapshot(&out));
            if let Err(message) = result {
                eprintln!("Thai Keyboard Visualiser: {message}");
                std::process::exit(1);
            }
            let _ = slint::quit_event_loop();
        }));
    });
}

/// Starts the app once the event loop is running: `NSApplication` (or
/// its Windows equivalent) exists, and the tray can be made.
fn start(args: Args, make_platform: fn(EventSink) -> Platform, geometry: Geometry, tray_title: &str, style: ModifierStyle) {
    let sink: EventSink = Arc::new(|event| dispatch_later(Event::Platform(event)));
    let platform = make_platform(sink);
    platform.shell.become_background_app();

    // The tray first: App::new reports the tray state straight away.
    let tray = match Tray::new(tray_title) {
        Ok(tray) => Some(tray),
        Err(message) => {
            eprintln!("Thai Keyboard Visualiser: no tray icon: {message}");
            None
        }
    };
    MenuEvent::set_event_handler(Some(|event: MenuEvent| {
        post(move |shell| {
            if let Some(command) = shell.tray.as_ref().and_then(|t| t.command_for(&event.id)) {
                shell.dispatch(Event::Menu(command));
            }
        })
    }));
    GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            post(move |shell| {
                if let Some(action) = shell.hotkeys.as_ref().and_then(|h| h.action_for(event.id)) {
                    shell.dispatch(Event::Hotkey(action));
                }
            })
        }
    }));

    let path = prefs_path();
    let prefs = path.as_deref().map(Preferences::load).unwrap_or_default();
    let (mut app, mut effects) = App::new(platform, prefs, path, geometry);
    if args.is_preview() {
        let mode = args.preview_mode.unwrap_or(DisplayMode::Thai(KeyState::Plain));
        effects.extend(app.start_preview(mode, args.shift_held, args.font.clone()));
    }

    let poll = Timer::default();
    poll.start(TimerMode::Repeated, Duration::from_millis(250), || dispatch_later(Event::PollTick));
    let monitor = Timer::default();
    monitor.start(TimerMode::Repeated, Duration::from_secs(2), || dispatch_later(Event::MonitorTick));

    let mut shell = Shell {
        app,
        tray,
        hotkeys: HotkeyRegistrar::new(),
        settings: None,
        style,
        reconcile: Timer::default(),
        close_hide: Timer::default(),
        _poll: poll,
        _monitor: monitor,
    };
    shell.run(effects);
    if args.open_settings {
        shell.dispatch(Event::Menu(MenuCommand::Settings));
        if let Some(out) = args.snapshot.clone() {
            snapshot_settings_later(out);
        }
    }
    SHELL.with(|cell| *cell.borrow_mut() = Some(shell));
}

/// Runs the live app (or a live preview) until Quit.
pub fn run(
    args: Args,
    make_platform: fn(EventSink) -> Platform,
    geometry: Geometry,
    tray_title: &'static str,
    style: ModifierStyle,
) -> Result<(), String> {
    Timer::single_shot(Duration::ZERO, move || start(args, make_platform, geometry, tray_title, style));
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())
}
