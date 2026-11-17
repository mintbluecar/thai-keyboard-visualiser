//! Launch flags (spec: Preview flags), as Swift's `PreviewOptions`:
//! `--preview-mode plain|shift|caps`, `--font <family>`, `--open-settings`,
//! `--snapshot <png>`, and `--geometry mac|pc75`.

use std::path::PathBuf;

use tkv_core::{DisplayMode, KeyState};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub preview_mode: Option<DisplayMode>,
    pub shift_held: bool,
    pub font: Option<String>,
    /// `mac` or `pc75`.
    pub geometry: Option<String>,
    pub snapshot: Option<PathBuf>,
    pub open_settings: bool,
}

impl Args {
    /// Any preview flag given: show a fixed preview instead of the live app.
    pub fn is_preview(&self) -> bool {
        self.preview_mode.is_some()
            || self.font.is_some()
            || self.geometry.is_some()
            || self.snapshot.is_some()
            || self.open_settings
    }
}

/// Parses the flags after the program name. Anything it doesn't know is
/// ignored (macOS may add `-psn_…`); a known flag with a bad value is an error.
pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let value = |flag: &str| -> Result<Option<String>, String> {
        match args.iter().position(|a| a == flag) {
            None => Ok(None),
            Some(i) => args.get(i + 1).cloned().map(Some).ok_or(format!("{flag} needs a value")),
        }
    };
    let mut out = Args::default();
    match value("--preview-mode")?.as_deref() {
        None => {}
        Some("plain") => out.preview_mode = Some(DisplayMode::Thai(KeyState::Plain)),
        Some("shift") => {
            out.preview_mode = Some(DisplayMode::Thai(KeyState::Shift));
            out.shift_held = true;
        }
        Some("caps") => out.preview_mode = Some(DisplayMode::CapsOutput(KeyState::Caps)),
        Some(other) => return Err(format!("--preview-mode must be plain, shift or caps, got {other}")),
    }
    out.geometry = match value("--geometry")? {
        None => None,
        Some(g) if g == "mac" || g == "pc75" => Some(g),
        Some(other) => return Err(format!("--geometry must be mac or pc75, got {other}")),
    };
    out.font = value("--font")?;
    out.snapshot = value("--snapshot")?.map(PathBuf::from);
    out.open_settings = args.iter().any(|a| a == "--open-settings");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tkv_core::{DisplayMode, KeyState};

    fn parse(list: &[&str]) -> Result<Args, String> {
        parse_args(&list.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn args_preview_shift_sets_shift_held() {
        let args = parse(&["--preview-mode", "shift", "--snapshot", "out.png"]).unwrap();
        assert_eq!(args.preview_mode, Some(DisplayMode::Thai(KeyState::Shift)));
        assert!(args.shift_held);
        assert_eq!(args.snapshot.as_deref(), Some(std::path::Path::new("out.png")));
        assert!(args.is_preview());

        let caps = parse(&["--preview-mode", "caps"]).unwrap();
        assert_eq!(caps.preview_mode, Some(DisplayMode::CapsOutput(KeyState::Caps)));
        assert!(!caps.shift_held);
    }

    #[test]
    fn args_unknown_geometry_is_error() {
        assert!(parse(&["--geometry", "iso"]).is_err());
        assert!(parse(&["--geometry"]).is_err(), "a flag missing its value");
        assert!(parse(&["--preview-mode", "loud"]).is_err());
        assert_eq!(parse(&["--geometry", "pc75"]).unwrap().geometry.as_deref(), Some("pc75"));
    }

    #[test]
    fn args_none_is_live_mode() {
        let args = parse(&[]).unwrap();
        assert_eq!(args, Args::default());
        assert!(!args.is_preview());
        // macOS may pass a process serial number to apps launched from Finder.
        assert!(!parse(&["-psn_0_12345"]).unwrap().is_preview());
    }

    #[test]
    fn args_font_and_open_settings() {
        let args = parse(&["--open-settings", "--font", "Sukhumvit Set"]).unwrap();
        assert!(args.open_settings);
        assert_eq!(args.font.as_deref(), Some("Sukhumvit Set"));
        assert_eq!(args.preview_mode, None);
        assert!(args.is_preview());
    }
}
