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
    use tkv_platform::mac::MacInputSources;
    use tkv_platform::{EventSink, InputSources};

    type Check = (&'static str, fn() -> Result<(), String>);

    pub fn run() {
        let checks: &[Check] = &[
            ("translator_matches_kedmanee_fixture", translator_matches_kedmanee_fixture),
            ("current_source_has_id", current_source_has_id),
            ("thai_is_detected_by_language", thai_is_detected_by_language),
            ("platform_status_is_mac", platform_status_is_mac),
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
}
