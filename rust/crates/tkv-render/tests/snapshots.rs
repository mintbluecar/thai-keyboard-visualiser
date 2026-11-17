//! Re-renders the six approved keyboard images (bundled fonts, Kedmanee
//! fixture, 1200 px wide) and compares them with `tests/approved/`.
//!
//! An intended visual change: re-render with `tkv-snapshot`, have the user
//! approve the new image, then copy it over the old one.

use std::collections::BTreeSet;
use std::path::PathBuf;

use tiny_skia::Pixmap;
use tkv_core::{DisplayMode, Geometry, KeyState};
use tkv_render::{fixture, render, FontSet, KeyboardState};

const WIDTH: u32 = 1200;

fn rendered(geometry: &Geometry, mode: &str) -> Pixmap {
    let (mode, shift_held) = match mode {
        "plain" => (DisplayMode::Thai(KeyState::Plain), false),
        "shift" => (DisplayMode::Thai(KeyState::Shift), true),
        "caps" => (DisplayMode::CapsOutput(KeyState::Caps), false),
        other => panic!("unknown mode {other}"),
    };
    let labels = fixture::kedmanee();
    let pressed = BTreeSet::new();
    let state = KeyboardState { geometry, labels: Some(&labels), mode, pressed: &pressed, shift_held, show_close: false };
    render(&state, &FontSet::bundled(), WIDTH)
}

fn assert_matches_approved(name: &str, geometry: Geometry, mode: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/approved/{name}-{mode}.png"));
    let approved = Pixmap::load_png(&path).unwrap_or_else(|e| panic!("loading {}: {e}", path.display()));
    let actual = rendered(&geometry, mode);
    assert_eq!((actual.width(), actual.height()), (approved.width(), approved.height()), "{name}-{mode} size");
    let differing = actual
        .data()
        .as_chunks::<4>().0.iter()
        .zip(approved.data().as_chunks::<4>().0.iter())
        .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 2))
        .count();
    let total = (actual.width() * actual.height()) as usize;
    assert!(
        differing * 1000 <= total,
        "{name}-{mode}: {differing} of {total} pixels differ from the approved image (limit 0.1%)"
    );
}

#[test]
fn mac_plain_matches_approved() { assert_matches_approved("mac", Geometry::macbook_ansi(), "plain"); }
#[test]
fn mac_shift_matches_approved() { assert_matches_approved("mac", Geometry::macbook_ansi(), "shift"); }
#[test]
fn mac_caps_matches_approved() { assert_matches_approved("mac", Geometry::macbook_ansi(), "caps"); }
#[test]
fn pc75_plain_matches_approved() { assert_matches_approved("pc75", Geometry::pc75_main_block(), "plain"); }
#[test]
fn pc75_shift_matches_approved() { assert_matches_approved("pc75", Geometry::pc75_main_block(), "shift"); }
#[test]
fn pc75_caps_matches_approved() { assert_matches_approved("pc75", Geometry::pc75_main_block(), "caps"); }
