//! Draws the keyboard into an RGBA pixel buffer, the same on every
//! operating system. Fonts come in as files; nothing here asks the system
//! for anything.

pub mod fixture;
pub mod font;
pub mod keyboard;
pub mod marks;
pub mod text;

pub use font::{FontFace, FontSet};
pub use keyboard::{aspect, close_button_rect, design_size, keyboard_rect, render, KeyboardState};
