//! Draws the keyboard into an RGBA pixel buffer, the same on every
//! operating system. Fonts come in as files; nothing here asks the system
//! for anything.

pub mod font;
pub mod marks;
pub mod text;

pub use font::{FontFace, FontSet};
