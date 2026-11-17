//! System-wide key presses through a listen-only `CGEventTap` (needs the
//! Input Monitoring permission). Port of
//! `swift/Sources/ThaiKeyboard/KeyEventMonitor.swift`. Events are turned
//! into `KeyEvent`s and handed to the sink; nothing about them is logged
//! or stored.

use std::ffi::c_void;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{mpsc, Arc};

use core_foundation::base::TCFType;
use core_foundation::runloop::{CFRunLoop, CFRunLoopRef};
use core_graphics::event::{
    CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType, CallbackResult, EventField,
};
use objc2_foundation::{NSString, NSUserDefaults};
use tkv_core::Key;

use crate::{key_from_mac_keycode, mac_keycode, EventSink, KeyEvent, KeyMonitor, PlatformEvent};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    // CoreGraphics/CGEvent.h
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
    fn CGEventTapIsEnabled(tap: *mut c_void) -> bool;
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
    // CoreGraphics/CGEventSource.h
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    fn CGEventSourceFlagsState(state_id: i32) -> u64;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

/// CGEventSource.h `kCGEventSourceStateCombinedSessionState`.
const COMBINED_SESSION_STATE: i32 = 0;
/// CGEventTypes.h `kCGEventFlagMaskShift` and `kCGEventFlagMaskAlphaShift`.
const FLAG_SHIFT: u64 = 1 << 17;
const FLAG_ALPHA_SHIFT: u64 = 1 << 16;
/// NSUserDefaults key: Input Monitoring has been asked for once already.
const REQUESTED_ACCESS_KEY: &str = "local.thaikeyboard.rust.didRequestListenEventAccess";

/// The kind of tap event, for `key_event`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TapKind {
    Down,
    Up,
    Flags,
}

/// The `KeyEvent` a tap event means: auto-repeat doesn't change which keys
/// are held, and keys the app doesn't draw are dropped.
pub fn key_event(kind: TapKind, keycode: u16, autorepeat: bool, flags: u64) -> Option<KeyEvent> {
    match kind {
        TapKind::Down if autorepeat => None,
        TapKind::Down => key_from_mac_keycode(keycode).map(KeyEvent::Down),
        TapKind::Up => key_from_mac_keycode(keycode).map(KeyEvent::Up),
        TapKind::Flags => {
            Some(KeyEvent::Flags { shift: flags & FLAG_SHIFT != 0, caps_lock: flags & FLAG_ALPHA_SHIFT != 0 })
        }
    }
}

/// One live tap and the thread whose run loop services it.
struct RunningTap {
    /// The tap's mach port, retained here (+1) so it can be checked from
    /// the main thread; released on drop.
    port: *mut c_void,
    run_loop: CFRunLoop,
    /// Whether the permission was granted when the tap started. Only a
    /// change from granted to not granted counts as a revocation.
    had_preflight: bool,
}

/// Raw CF pointers handed from the tap thread to the main thread.
struct Handoff(*mut c_void, CFRunLoopRef);
unsafe impl Send for Handoff {}

impl RunningTap {
    /// Creates the tap on its own thread, so a busy main thread never
    /// stalls it. `None` if the system refused (no permission yet): without
    /// Input Monitoring it may hand back a tap that can't be enabled, so a
    /// tap only counts once it is enabled.
    fn start(sink: EventSink) -> Option<RunningTap> {
        let (tx, rx) = mpsc::channel::<Option<Handoff>>();
        std::thread::Builder::new()
            .name("tkv-key-tap".into())
            .spawn(move || {
                let port_for_callback = Arc::new(AtomicPtr::<c_void>::new(std::ptr::null_mut()));
                let port_in_cb = port_for_callback.clone();
                let tap = CGEventTap::new(
                    CGEventTapLocation::Session,
                    CGEventTapPlacement::HeadInsertEventTap,
                    CGEventTapOptions::ListenOnly,
                    vec![CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged],
                    move |_proxy, kind, event| {
                        let tap_kind = match kind {
                            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                                let port = port_in_cb.load(Ordering::Acquire);
                                if !port.is_null() {
                                    unsafe { CGEventTapEnable(port, true) };
                                }
                                return CallbackResult::Keep;
                            }
                            CGEventType::KeyDown => TapKind::Down,
                            CGEventType::KeyUp => TapKind::Up,
                            CGEventType::FlagsChanged => TapKind::Flags,
                            _ => return CallbackResult::Keep,
                        };
                        let keycode = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
                        let repeat = event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
                        if let Some(key) = key_event(tap_kind, keycode, repeat, event.get_flags().bits()) {
                            sink(PlatformEvent::Key(key));
                        }
                        CallbackResult::Keep
                    },
                );
                let Ok(tap) = tap else {
                    let _ = tx.send(None);
                    return;
                };
                let port = tap.mach_port().as_concrete_TypeRef() as *mut c_void;
                port_for_callback.store(port, Ordering::Release);
                let Ok(source) = tap.mach_port().create_runloop_source(0) else {
                    let _ = tx.send(None);
                    return;
                };
                let run_loop = CFRunLoop::get_current();
                run_loop.add_source(&source, unsafe { core_foundation::runloop::kCFRunLoopCommonModes });
                tap.enable();
                if !unsafe { CGEventTapIsEnabled(port) } {
                    let _ = tx.send(None);
                    return; // dropping `tap` invalidates it, on this thread
                }
                // +1 for the main thread's `RunningTap`, released there.
                unsafe { core_foundation::base::CFRetain(port as *const c_void) };
                let _ = tx.send(Some(Handoff(port, run_loop.as_concrete_TypeRef())));
                CFRunLoop::run_current();
                drop(tap); // invalidated on the thread that ran it
            })
            .ok()?;
        let Handoff(port, run_loop) = rx.recv().ok()??;
        Some(RunningTap {
            port,
            run_loop: unsafe { CFRunLoop::wrap_under_get_rule(run_loop) },
            had_preflight: unsafe { CGPreflightListenEventAccess() },
        })
    }

    /// `false` once the system disabled the tap for good, or the permission
    /// went from granted to revoked.
    fn is_healthy(&self) -> bool {
        unsafe { CGEventTapIsEnabled(self.port) && !(self.had_preflight && !CGPreflightListenEventAccess()) }
    }
}

impl Drop for RunningTap {
    /// Ends the tap's run loop; its thread then invalidates the tap.
    fn drop(&mut self) {
        self.run_loop.stop();
        unsafe { CFRelease(self.port) };
    }
}

pub struct MacKeyMonitor {
    sink: EventSink,
    running: Option<RunningTap>,
    started: bool,
}

impl MacKeyMonitor {
    pub fn new(sink: EventSink) -> MacKeyMonitor {
        MacKeyMonitor { sink, running: None, started: false }
    }

    /// Asks for Input Monitoring once ever, the first time it's missing.
    fn request_access_once() {
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = NSString::from_str(REQUESTED_ACCESS_KEY);
        if unsafe { CGPreflightListenEventAccess() } || defaults.boolForKey(&key) {
            return;
        }
        defaults.setBool_forKey(true, &key);
        unsafe { CGRequestListenEventAccess() };
    }
}

impl KeyMonitor for MacKeyMonitor {
    fn start(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        Self::request_access_once();
        self.tick();
    }

    /// Every 2 s: with no tap, try to make one (so a permission granted
    /// while running takes effect without a relaunch); with one, check it
    /// is alive and tear it down if not, so it is recreated later.
    fn tick(&mut self) {
        if !self.started {
            return;
        }
        match &self.running {
            Some(tap) if !tap.is_healthy() => {
                self.running = None;
                (self.sink)(PlatformEvent::KeyMonitorRunningChanged);
            }
            Some(_) => {}
            None => {
                if let Some(tap) = RunningTap::start(self.sink.clone()) {
                    self.running = Some(tap);
                    (self.sink)(PlatformEvent::KeyMonitorRunningChanged);
                }
            }
        }
    }

    /// `true` while the tap runs, or when the system reports the permission.
    fn key_presses_allowed(&self) -> bool {
        self.running.is_some() || unsafe { CGPreflightListenEventAccess() }
    }

    fn is_down(&self, key: Key) -> bool {
        mac_keycode(key).is_some_and(|code| unsafe { CGEventSourceKeyState(COMBINED_SESSION_STATE, code) })
    }

    fn flags(&self) -> (bool, bool) {
        let flags = unsafe { CGEventSourceFlagsState(COMBINED_SESSION_STATE) };
        (flags & FLAG_SHIFT != 0, flags & FLAG_ALPHA_SHIFT != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: u64 = 1 << 17; // kCGEventFlagMaskShift
    const ALPHA_SHIFT: u64 = 1 << 16; // kCGEventFlagMaskAlphaShift

    #[test]
    fn event_from_keydown_ignores_autorepeat() {
        assert_eq!(key_event(TapKind::Down, 12, false, 0), Some(KeyEvent::Down(Key::Q)));
        assert_eq!(key_event(TapKind::Down, 12, true, 0), None);
        assert_eq!(key_event(TapKind::Up, 12, false, 0), Some(KeyEvent::Up(Key::Q)));
    }

    #[test]
    fn event_from_flags_reads_shift_and_alpha_shift() {
        assert_eq!(key_event(TapKind::Flags, 56, false, SHIFT), Some(KeyEvent::Flags { shift: true, caps_lock: false }));
        assert_eq!(
            key_event(TapKind::Flags, 57, false, ALPHA_SHIFT),
            Some(KeyEvent::Flags { shift: false, caps_lock: true })
        );
        assert_eq!(key_event(TapKind::Flags, 59, false, 0), Some(KeyEvent::Flags { shift: false, caps_lock: false }));
    }

    #[test]
    fn unknown_keycode_is_dropped() {
        assert_eq!(key_event(TapKind::Down, 0x7F, false, 0), None);
        assert_eq!(key_event(TapKind::Up, 0x7F, false, 0), None);
    }
}
