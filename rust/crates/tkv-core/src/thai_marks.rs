/// `true` when `s` is a single Unicode scalar that is a Thai combining
/// mark: U+0E31, U+0E33–U+0E3A (vowel signs, including sara am), or
/// U+0E47–U+0E4E (tone marks and other combining signs). These need a
/// base letter and must never be drawn with a dotted circle, box or ghost
/// base.
pub fn is_combining_mark(s: &str) -> bool {
    let mut scalars = s.chars();
    match (scalars.next(), scalars.next()) {
        (Some(c), None) => matches!(c as u32, 0x0E31 | 0x0E33..=0x0E3A | 0x0E47..=0x0E4E),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combining_marks_detected() {
        for m in ["\u{0E31}", "\u{0E34}", "\u{0E35}", "\u{0E36}", "\u{0E37}", "\u{0E38}", "\u{0E39}", "\u{0E3A}",
                  "\u{0E47}", "\u{0E48}", "\u{0E49}", "\u{0E4A}", "\u{0E4B}", "\u{0E4C}", "\u{0E4D}", "\u{0E4E}"] {
            assert!(is_combining_mark(m), "{m:?}");
        }
    }

    #[test]
    fn sara_am_is_treated_as_mark() {
        // ำ needs a base too.
        assert!(is_combining_mark("\u{0E33}"));
    }

    #[test]
    fn consonants_and_latin_are_not_marks() {
        for s in ["ก", "ๆ", "ไ", "q", "", "%", "\u{0E31}\u{0E31}"] {
            assert!(!is_combining_mark(s), "{s:?}");
        }
    }
}
