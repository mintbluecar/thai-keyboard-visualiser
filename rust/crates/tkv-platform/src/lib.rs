//! The operating-system layer, behind traits. Nothing else in the
//! workspace calls OS APIs. Everything here speaks in points with the
//! origin top-left and y down; the per-OS modules convert at their edges.

pub mod events;
pub mod flip;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod mac_keycodes;
pub mod traits;

pub use events::{EventSink, KeyEvent, PlatformEvent};
pub use flip::flip_y;
pub use mac_keycodes::{key_from_mac_keycode, mac_keycode};
pub use traits::{
    AppShell, FontFile, Fonts, InputSources, KeyMonitor, LoginItem, OverlayWindow, Platform, Screens, SettingsLinks,
};

/// The Mac implementation of every trait. Events from it reach `sink`,
/// possibly from another thread.
#[cfg(target_os = "macos")]
pub fn mac_platform(sink: EventSink) -> Platform {
    let _ = sink;
    todo!("filled in by Plan 2 Tasks 6–9")
}
