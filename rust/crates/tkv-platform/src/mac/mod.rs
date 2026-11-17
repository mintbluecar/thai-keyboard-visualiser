//! macOS implementations of the platform traits. Ported from the Swift
//! app (`swift/Sources/ThaiKeyboard*`); each file names the Swift source.

mod carbon;
pub mod input_sources;

pub use input_sources::MacInputSources;
