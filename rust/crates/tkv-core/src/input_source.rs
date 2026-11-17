/// An input source (keyboard layout) the system knows about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputSourceInfo {
    pub id: String,
    pub name: String,
    pub is_thai: bool,
}

/// macOS: `true` when the source's primary language (the first entry of
/// `kTISPropertyInputSourceLanguages`) is Thai, "th" or "th-…". Later
/// entries are only languages it can type (Unicode Hex Input lists "th"),
/// so they don't count.
pub fn is_thai_languages(languages: &[String]) -> bool {
    languages.first().is_some_and(|primary| primary == "th" || primary.starts_with("th-"))
}

/// Windows: `true` when a layout's language id (the low word of its HKL)
/// has primary language `LANG_THAI` (0x1E), whatever the sublanguage.
pub fn is_thai_langid(langid: u16) -> bool {
    const LANG_THAI: u16 = 0x1E;
    langid & 0x3FF == LANG_THAI
}

/// Which Thai source to switch to: the one used last if it's still turned
/// on, otherwise the first turned-on Thai source; `None` when there is none.
pub fn thai_source_to_select(last_used: Option<&str>, enabled: &[InputSourceInfo]) -> Option<String> {
    let mut thai = enabled.iter().filter(|s| s.is_thai);
    if let Some(last) = last_used {
        if thai.clone().any(|s| s.id == last) {
            return Some(last.to_string());
        }
    }
    thai.next().map(|s| s.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn langs(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    fn src(id: &str, is_thai: bool) -> InputSourceInfo {
        InputSourceInfo { id: id.into(), name: id.into(), is_thai }
    }

    #[test]
    fn is_thai() {
        assert!(is_thai_languages(&langs(&["th"])));
        assert!(is_thai_languages(&langs(&["th-TH"])));
        assert!(!is_thai_languages(&langs(&["en", "zh-Hans"])));
        assert!(!is_thai_languages(&langs(&[])));
    }

    #[test]
    fn is_thai_checks_only_the_primary_language() {
        assert!(!is_thai_languages(&langs(&["", "en", "fr", "th"])));
        assert!(!is_thai_languages(&langs(&["en", "th"])));
        assert!(is_thai_languages(&langs(&["th", "en"])));
        assert!(!is_thai_languages(&langs(&["thv"])));
    }

    #[test]
    fn is_thai_langid_cases() {
        assert!(is_thai_langid(0x041E));
        assert!(!is_thai_langid(0x0409));
        assert!(is_thai_langid(0x081E));
        assert!(!is_thai_langid(0x041F)); // Turkish, one off
    }

    #[test]
    fn thai_source_to_select_prefers_last_used() {
        let enabled = [src("abc", false), src("thai", true), src("patta", true)];
        assert_eq!(thai_source_to_select(Some("patta"), &enabled), Some("patta".into()));
    }

    #[test]
    fn thai_source_to_select_falls_back_to_first_thai() {
        let enabled = [src("abc", false), src("thai", true), src("patta", true)];
        assert_eq!(thai_source_to_select(None, &enabled), Some("thai".into()));
        assert_eq!(thai_source_to_select(Some("gone"), &[src("abc", false), src("patta", true)]), Some("patta".into()));
    }

    #[test]
    fn thai_source_to_select_ignores_non_thai_last_used() {
        assert_eq!(thai_source_to_select(Some("abc"), &[src("abc", false), src("thai", true)]), Some("thai".into()));
    }

    #[test]
    fn thai_source_to_select_none_without_thai() {
        assert_eq!(thai_source_to_select(None, &[src("abc", false)]), None);
    }
}
