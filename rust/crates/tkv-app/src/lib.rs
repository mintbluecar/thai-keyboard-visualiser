//! Thai Keyboard Visualiser: the app's state (`app`) and, from Task 10,
//! the shell that wires it to the event loop, tray, hotkeys and Settings.

pub mod app;
pub mod args;
pub mod hotkeys;
pub mod settings;
pub mod shell;
pub mod snapshot;
pub mod tray;
#[cfg(test)]
mod app_tests;
#[cfg(test)]
mod fake;
