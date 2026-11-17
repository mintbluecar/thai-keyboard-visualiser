//! Platform-free logic for the Thai Keyboard Visualiser: everything that
//! doesn't touch an operating system API, so it can be tested anywhere.
//! Coordinates are points with the origin top-left and y growing down.

pub mod compatibility;
pub mod geometry;
pub mod hotkeys;
pub mod input_source;
pub mod key;
pub mod labels;
pub mod placement;
pub mod preferences;
pub mod pressed;
pub mod rect;
pub mod thai_marks;
pub mod visibility;

pub use compatibility::{CompatibilityReport, MacKeyboardType, PlatformStatus, WinKeyboardFamily};
pub use geometry::{Geometry, KeyKind, KeySpec, UnitRect};
pub use hotkeys::{default_hotkeys, HotkeyAction, HotkeyBinding, ModifierStyle, Modifiers};
pub use input_source::InputSourceInfo;
pub use key::Key;
pub use labels::{display_mode, DisplayMode, KeyState, KeyTranslator, LabelTable};
pub use placement::{visible_frame_containing, ScreenInfo, SnapTarget, FALLBACK_VISIBLE};
pub use preferences::Preferences;
pub use pressed::PressedKeys;
pub use rect::Rect;
pub use thai_marks::is_combining_mark;
pub use visibility::Visibility;
