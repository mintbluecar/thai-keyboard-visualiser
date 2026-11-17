//! Checks against the real macOS system, run on the main thread (TIS and
//! AppKit require it). Each check prints its name; the first failure exits
//! non-zero. On other systems this does nothing.

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::Arc;

    use tkv_core::{Geometry, LabelTable, PlatformStatus};
    use tkv_platform::mac::{MacFonts, MacInputSources, MacScreens};
    use tkv_platform::{EventSink, FontFile, Fonts, InputSources, Screens};
    use tkv_render::FontFace;

    type Check = (&'static str, fn() -> Result<(), String>);

    pub fn run() {
        let checks: &[Check] = &[
            ("translator_matches_kedmanee_fixture", translator_matches_kedmanee_fixture),
            ("current_source_has_id", current_source_has_id),
            ("thai_is_detected_by_language", thai_is_detected_by_language),
            ("platform_status_is_mac", platform_status_is_mac),
            ("thai_families_include_thonburi_and_skip_dot_names", thai_families_include_thonburi_and_skip_dot_names),
            ("family_file_for_thonburi_loads_with_thai", family_file_for_thonburi_loads_with_thai),
            ("family_file_unknown_is_none", family_file_unknown_is_none),
            ("system_thai_loads_with_thai", system_thai_loads_with_thai),
            ("screens_nonempty_with_positive_visible_area", screens_nonempty_with_positive_visible_area),
            ("main_screen_frame_starts_at_origin", main_screen_frame_starts_at_origin),
        ];
        for (name, check) in checks {
            match check() {
                Ok(()) => println!("ok   {name}"),
                Err(why) => {
                    println!("FAIL {name}: {why}");
                    std::process::exit(1);
                }
            }
        }
        println!("mac_system: {} checks passed", checks.len());
    }

    fn sink() -> EventSink {
        Arc::new(|_| {})
    }

    fn translator_matches_kedmanee_fixture() -> Result<(), String> {
        let sources = MacInputSources::new(sink());
        let translator = sources.translator("com.apple.keylayout.Thai").ok_or("no Thai layout installed")?;
        let keys = Geometry::macbook_ansi().character_keys();
        let live = LabelTable::new(&*translator, &keys);
        let fixture = tkv_render::fixture::kedmanee();
        for key in &keys {
            for state in tkv_core::KeyState::ALL {
                let (a, b) = (live.label(*key, state), fixture.label(*key, state));
                if a != b {
                    return Err(format!("{key:?} {state:?}: live {a:?}, fixture {b:?}"));
                }
            }
        }
        Ok(())
    }

    fn current_source_has_id() -> Result<(), String> {
        let current = MacInputSources::new(sink()).current();
        if current.id.is_empty() { Err(format!("{current:?}")) } else { Ok(()) }
    }

    fn thai_is_detected_by_language() -> Result<(), String> {
        let sources = MacInputSources::new(sink());
        if sources.enabled_thai().iter().any(|s| !s.is_thai) {
            return Err("enabled_thai returned a non-Thai source".into());
        }
        if sources.current().id == "com.apple.keylayout.ABC" && sources.current().is_thai {
            return Err("ABC detected as Thai".into());
        }
        Ok(())
    }

    fn platform_status_is_mac() -> Result<(), String> {
        match MacInputSources::new(sink()).platform_status(true) {
            PlatformStatus::Mac { input_monitoring: true, .. } => Ok(()),
            other => Err(format!("{other:?}")),
        }
    }

    fn loads_thai(file: &FontFile) -> Result<(), String> {
        let face = FontFace::from_file(&file.path, file.index).ok_or(format!("can't load {file:?}"))?;
        if face.has_glyphs_for("ก") { Ok(()) } else { Err(format!("{file:?} has no ก")) }
    }

    fn thai_families_include_thonburi_and_skip_dot_names() -> Result<(), String> {
        let families = MacFonts.thai_families();
        if !families.iter().any(|f| f == "Thonburi") {
            return Err(format!("no Thonburi in {families:?}"));
        }
        if families.iter().any(|f| f.starts_with('.')) {
            return Err("a hidden (dot) family is listed".into());
        }
        let mut sorted = families.clone();
        sorted.sort();
        if sorted != families { Err("not sorted".into()) } else { Ok(()) }
    }

    fn family_file_for_thonburi_loads_with_thai() -> Result<(), String> {
        loads_thai(&MacFonts.family_file("Thonburi").ok_or("no file for Thonburi")?)
    }

    fn family_file_unknown_is_none() -> Result<(), String> {
        match MacFonts.family_file("No Such Family Anywhere") {
            None => Ok(()),
            Some(f) => Err(format!("got {f:?}")),
        }
    }

    fn system_thai_loads_with_thai() -> Result<(), String> {
        loads_thai(&MacFonts.system_thai())
    }

    fn screens_nonempty_with_positive_visible_area() -> Result<(), String> {
        let screens = MacScreens::new(sink()).screens();
        if screens.is_empty() {
            return Err("no screens".into());
        }
        match screens.iter().find(|s| s.visible.w <= 0.0 || s.visible.h <= 0.0) {
            Some(s) => Err(format!("{s:?}")),
            None => Ok(()),
        }
    }

    fn main_screen_frame_starts_at_origin() -> Result<(), String> {
        let main = MacScreens::new(sink()).screens()[0];
        let inside = main.visible.y >= main.frame.y && main.visible.max_y() <= main.frame.max_y();
        if main.frame.x == 0.0 && main.frame.y == 0.0 && inside { Ok(()) } else { Err(format!("{main:?}")) }
    }
}
