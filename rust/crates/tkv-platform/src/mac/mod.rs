//! macOS implementations of the platform traits. Ported from the Swift
//! app (`swift/Sources/ThaiKeyboard*`); each file names the Swift source.

mod carbon;
pub mod fonts;
pub mod input_sources;
pub mod key_monitor;
pub mod screens;

pub use fonts::MacFonts;
pub use input_sources::MacInputSources;
pub use key_monitor::MacKeyMonitor;
pub use screens::MacScreens;
