//! Platform-free logic for the Thai Keyboard Visualiser: everything that
//! doesn't touch an operating system API, so it can be tested anywhere.
//! Coordinates are points with the origin top-left and y growing down.

pub mod geometry;
pub mod key;

pub use geometry::{Geometry, KeyKind, KeySpec, UnitRect};
pub use key::Key;
