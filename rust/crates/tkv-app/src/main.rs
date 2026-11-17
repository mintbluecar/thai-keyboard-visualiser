//! Thai Keyboard Visualiser.

use std::process::ExitCode;

use tkv_app::args::parse_args;

fn main() -> ExitCode {
    let args = match parse_args(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(args) => args,
        Err(message) => {
            eprintln!("Thai Keyboard Visualiser: {message}");
            return ExitCode::FAILURE;
        }
    };
    match platform_main(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Thai Keyboard Visualiser: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "macos")]
fn platform_main(args: tkv_app::args::Args) -> Result<(), String> {
    use std::sync::Arc;

    use tkv_core::{Geometry, LabelTable, Preferences};
    use tkv_platform::mac::{MacFonts, MacInputSources};
    use tkv_platform::InputSources;

    if let (Some(out), false) = (&args.snapshot, args.open_settings) {
        fn builtin_thai(geometry: &Geometry) -> Option<LabelTable> {
            let sources = MacInputSources::new(Arc::new(|_| {}));
            let translator = sources.translator(&sources.fallback_thai_id()?)?;
            Some(LabelTable::new(&*translator, &geometry.character_keys()))
        }
        let saved_font = tkv_app::shell::prefs_path().map(|p| Preferences::load(&p)).and_then(|p| p.font_family);
        return tkv_app::snapshot::write_snapshot(&args, out, &MacFonts, builtin_thai, saved_font);
    }
    tkv_app::shell::run(args, tkv_platform::mac_platform, Geometry::macbook_ansi(), "ก", tkv_core::ModifierStyle::Mac)
}

#[cfg(not(target_os = "macos"))]
fn platform_main(_args: tkv_app::args::Args) -> Result<(), String> {
    Err("this platform arrives in Plan 3".into())
}
