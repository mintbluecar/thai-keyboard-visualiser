//! macOS implementations of the platform traits. Ported from the Swift
//! app (`swift/Sources/ThaiKeyboard*`); each file names the Swift source.

mod carbon;
pub mod fonts;
pub mod input_sources;
pub mod screens;

pub use fonts::MacFonts;
pub use input_sources::MacInputSources;
pub use screens::MacScreens;
