//! `--snapshot <png>` without `--open-settings`: renders the keyboard
//! straight to a PNG, with no window or event loop (spec: Preview flags).
//! For `mac` the labels come from the system's built-in Thai layout; for
//! `pc75`, which can't be read on a Mac, from the Kedmanee test fixture.

use std::collections::BTreeSet;
use std::path::Path;

use tkv_core::{DisplayMode, Geometry, KeyState, LabelTable};
use tkv_platform::{FontFile, Fonts};
use tkv_render::{FontFace, FontSet, KeyboardState};

use crate::args::Args;

/// The PNG's width in pixels.
pub const SNAPSHOT_WIDTH: u32 = 1200;

/// Labels for `geometry` read from the running system, if it can.
pub type SystemLabels = fn(&Geometry) -> Option<LabelTable>;

pub fn write_snapshot(args: &Args, out: &Path, fonts_source: &dyn Fonts, system_labels: SystemLabels, saved_font: Option<String>) -> Result<(), String> {
    let pc75 = args.geometry.as_deref() == Some("pc75");
    let geometry = if pc75 { Geometry::pc75_main_block() } else { Geometry::macbook_ansi() };
    let labels = if pc75 {
        tkv_render::fixture::kedmanee()
    } else {
        system_labels(&geometry).ok_or("the built-in Thai layout couldn't be read")?
    };

    let mut fonts = FontSet::bundled();
    let load = |file: FontFile| FontFace::from_file(&file.path, file.index);
    if let Some(face) = load(fonts_source.system_thai()) {
        fonts.system_thai = face;
    }
    if let Some(family) = args.font.clone().or(saved_font) {
        fonts.thai = fonts_source.family_file(&family).and_then(load);
    }

    let state = KeyboardState {
        geometry: &geometry,
        labels: Some(&labels),
        mode: args.preview_mode.unwrap_or(DisplayMode::Thai(KeyState::Plain)),
        pressed: &BTreeSet::new(),
        shift_held: args.shift_held,
        show_close: false,
    };
    tkv_render::render(&state, &fonts, SNAPSHOT_WIDTH)
        .save_png(out)
        .map_err(|e| format!("writing {}: {e}", out.display()))
}
