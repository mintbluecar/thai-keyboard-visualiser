//! Renders the keyboard to a PNG, for review and snapshot tests.
//!
//! tkv-snapshot --geometry mac|pc75 --mode plain|shift|caps [--font <path>[#index]]
//!              [--pressed Q,ShiftLeft] [--close] --width <px> --out <png>
//!
//! Labels come from the test fixture (`tkv_render::fixture`), never a live
//! layout.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

use tkv_core::{DisplayMode, Geometry, Key, KeyState};
use tkv_render::{fixture, render, FontFace, FontSet, KeyboardState};

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("tkv-snapshot: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let value = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned();

    let geometry = match value("--geometry").as_deref() {
        Some("mac") => Geometry::macbook_ansi(),
        Some("pc75") => Geometry::pc75_main_block(),
        other => return Err(format!("--geometry must be mac or pc75, got {other:?}")),
    };
    let (mode, shift_held) = match value("--mode").as_deref().unwrap_or("plain") {
        "plain" => (DisplayMode::Thai(KeyState::Plain), false),
        "shift" => (DisplayMode::Thai(KeyState::Shift), true),
        "caps" => (DisplayMode::CapsOutput(KeyState::Caps), false),
        other => return Err(format!("--mode must be plain, shift or caps, got {other:?}")),
    };
    let mut fonts = FontSet::bundled();
    if let Some(spec) = value("--font") {
        let (path, index) = match spec.rsplit_once('#') {
            Some((p, i)) => (p.to_string(), i.parse().map_err(|_| format!("bad face index in {spec}"))?),
            None => (spec.clone(), 0),
        };
        fonts.thai = Some(FontFace::from_file(Path::new(&path), index).ok_or(format!("can't load font {spec}"))?);
    }
    let mut pressed = BTreeSet::new();
    if let Some(list) = value("--pressed") {
        for name in list.split(',') {
            let key: Key = serde_json::from_value(serde_json::Value::String(name.into()))
                .map_err(|_| format!("unknown key {name}"))?;
            pressed.insert(key);
        }
    }
    let width: u32 = value("--width").unwrap_or("1200".into()).parse().map_err(|_| "--width must be a number")?;
    let out = value("--out").ok_or("--out <png> is required")?;

    let labels = fixture::kedmanee();
    let state = KeyboardState {
        geometry: &geometry,
        labels: Some(&labels),
        mode,
        pressed: &pressed,
        shift_held,
        show_close: args.iter().any(|a| a == "--close"),
    };
    render(&state, &fonts, width).save_png(&out).map_err(|e| format!("writing {out}: {e}"))
}
