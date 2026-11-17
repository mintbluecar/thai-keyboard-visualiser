//! Draws the keyboard into an RGBA pixel buffer, the same on every
//! operating system. Fonts come in as files; nothing here asks the system
//! for anything.

pub mod fixture;
pub mod font;
pub mod keyboard;
pub mod marks;
pub mod sample;
pub mod text;

pub use font::{face_index_for_postscript, FontFace, FontSet};
pub use sample::{render_font_sample, to_straight_rgba, SAMPLE_ITEMS};
pub use keyboard::{aspect, close_button_rect, design_size, keyboard_rect, render, KeyboardState};
