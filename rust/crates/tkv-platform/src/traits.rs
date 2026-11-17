//! One trait per OS service. Each OS module implements all of them.
//! Events go out through the `EventSink` given at construction.

use std::path::PathBuf;

use tkv_core::{InputSourceInfo, Key, KeyTranslator, PlatformStatus, Rect, ScreenInfo};

/// A font file and the face to use inside it (`.ttc` collections hold several).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFile {
    pub path: PathBuf,
    pub index: u32,
}

/// Keyboard layouts ("input sources" on the Mac). Sends `InputSourceChanged`.
pub trait InputSources {
    fn current(&self) -> InputSourceInfo;
    fn enabled_thai(&self) -> Vec<InputSourceInfo>;
    /// Switches to the source; `false` if the system refused.
    fn select(&mut self, id: &str) -> bool;
    fn translator(&self, id: &str) -> Option<Box<dyn KeyTranslator>>;
    fn current_translator(&self) -> Option<Box<dyn KeyTranslator>>;
    /// Labels to draw before any Thai source was seen (Mac: "com.apple.keylayout.Thai").
    fn fallback_thai_id(&self) -> Option<String>;
    fn platform_status(&self, key_presses_allowed: bool) -> PlatformStatus;
    /// Called every 250 ms by the app (Windows polls here; Mac does nothing).
    fn poll(&mut self);
}

/// Watches key presses system-wide. Sends `Key` and `KeyMonitorRunningChanged`.
pub trait KeyMonitor {
    fn start(&mut self);
    /// Called every 2 s by the app (Mac re-checks the tap's health).
    fn tick(&mut self);
    fn key_presses_allowed(&self) -> bool;
    fn is_down(&self, key: Key) -> bool;
    /// (shift, caps_lock) as the system reports them now.
    fn flags(&self) -> (bool, bool);
}

/// The keyboard window. Never takes focus. Sends `FrameChangedByUser`,
/// `PointerInside` and `CloseClicked`.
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

/// Sends `ScreensChanged`.
pub trait Screens {
    /// The first is the main screen.
    fn screens(&self) -> Vec<ScreenInfo>;
}

pub trait Fonts {
    /// Installed families that can draw Thai, sorted.
    fn thai_families(&self) -> Vec<String>;
    /// `None` when the family isn't installed.
    fn family_file(&self, family: &str) -> Option<FontFile>;
    fn system_thai(&self) -> FontFile;
}

pub trait LoginItem {
    /// Turns start-at-login on or off; the error is shown to the user.
    fn apply(&mut self, on: bool) -> Result<(), String>;
}

/// Opens the system page that fixes a compatibility action item.
pub trait SettingsLinks {
    fn has_link(&self, action_item: &str) -> bool;
    fn open(&self, action_item: &str);
}

pub trait AppShell {
    /// No Dock/taskbar presence (Mac: accessory activation policy).
    fn become_background_app(&self);
    /// Brings the app forward (only Settings does this).
    fn activate(&self);
}

/// Every OS service the app uses.
pub struct Platform {
    pub sources: Box<dyn InputSources>,
    pub keys: Box<dyn KeyMonitor>,
    pub overlay: Box<dyn OverlayWindow>,
    pub screens: Box<dyn Screens>,
    pub fonts: Box<dyn Fonts>,
    pub login: Box<dyn LoginItem>,
    pub links: Box<dyn SettingsLinks>,
    pub shell: Box<dyn AppShell>,
}
