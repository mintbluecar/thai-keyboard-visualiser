//! What the platform layer tells the app.

use tkv_core::{Key, Rect};

/// A key press seen by the key monitor. Used only to light keys.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    Down(Key),
    Up(Key),
    Flags { shift: bool, caps_lock: bool },
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum PlatformEvent {
    InputSourceChanged,
    Key(KeyEvent),
    /// The key monitor started or stopped (e.g. permission granted or revoked).
    KeyMonitorRunningChanged,
    /// Only for moves/resizes the user made; never for `set_frame`.
    FrameChangedByUser(Rect),
    PointerInside(bool),
    CloseClicked,
    ScreensChanged,
}

/// Called from any thread; the app queues each event onto its event loop,
/// so an event never re-enters the app while it is handling another.
pub type EventSink = std::sync::Arc<dyn Fn(PlatformEvent) + Send + Sync>;
