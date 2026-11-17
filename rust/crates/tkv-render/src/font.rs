use std::path::Path;
use std::sync::Arc;

use rustybuzz::ttf_parser;

/// A font face loaded from bytes (one face of a `.ttf`/`.otf`/`.ttc`).
#[derive(Clone)]
pub struct FontFace {
    data: Arc<Vec<u8>>,
    index: u32,
}

impl std::fmt::Debug for FontFace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontFace({:?} #{})", self.family_name(), self.index)
    }
}

impl FontFace {
    /// `None` when the bytes aren't a font with face `index`.
    pub fn from_bytes(data: Vec<u8>, index: u32) -> Option<FontFace> {
        rustybuzz::Face::from_slice(&data, index)?;
        Some(FontFace { data: Arc::new(data), index })
    }

    pub fn from_file(path: &Path, index: u32) -> Option<FontFace> {
        FontFace::from_bytes(std::fs::read(path).ok()?, index)
    }

    /// The face, for shaping and outlines. Always succeeds: checked on load.
    pub fn face(&self) -> rustybuzz::Face<'_> {
        rustybuzz::Face::from_slice(&self.data, self.index).expect("checked in from_bytes")
    }

    /// `true` when every scalar of `text` has a glyph in this face.
    pub fn has_glyphs_for(&self, text: &str) -> bool {
        let face = self.face();
        text.chars().all(|c| face.glyph_index(c).is_some_and(|g| g.0 != 0))
    }

    /// The typographic family name, if the font names one.
    pub fn family_name(&self) -> Option<String> {
        let face = ttf_parser::Face::parse(&self.data, self.index).ok()?;
        face.names()
            .into_iter()
            .filter(|n| n.name_id == ttf_parser::name_id::TYPOGRAPHIC_FAMILY || n.name_id == ttf_parser::name_id::FAMILY)
            .find_map(|n| n.to_string())
    }
}

/// The fonts a keyboard is drawn with.
#[derive(Clone, Debug)]
pub struct FontSet {
    /// The user's chosen Thai font; `None` means the system Thai font.
    pub thai: Option<FontFace>,
    /// The fallback for Thai labels the chosen font can't draw.
    pub system_thai: FontFace,
    /// Modifier labels.
    pub latin: FontFace,
    /// The blue US corner letters.
    pub latin_bold: FontFace,
}

impl FontSet {
    /// The fonts committed in `fonts/` (Noto, SIL Open Font License), so
    /// drawings come out the same on every machine. `thai` is `None`.
    pub fn bundled() -> FontSet {
        let load = |bytes: &[u8]| FontFace::from_bytes(bytes.to_vec(), 0).expect("bundled font parses");
        FontSet {
            thai: None,
            system_thai: load(include_bytes!("../fonts/NotoSansThai-Regular.ttf")),
            latin: load(include_bytes!("../fonts/NotoSans-Regular.ttf")),
            latin_bold: load(include_bytes!("../fonts/NotoSans-Bold.ttf")),
        }
    }

    /// The font to draw `text` in: the first of the chosen Thai font, the
    /// system Thai font and the Latin font with a glyph for every scalar.
    pub fn thai_for(&self, text: &str) -> &FontFace {
        // The chosen font, then the system Thai font, then Latin (the bundled
        // Thai font has no "/" or "_", which Kedmanee types on 2 and 3).
        [self.thai.as_ref(), Some(&self.system_thai), Some(&self.latin)]
            .into_iter()
            .flatten()
            .find(|font| font.has_glyphs_for(text))
            .unwrap_or(&self.system_thai)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_thai_has_ko_kai() {
        assert!(FontSet::bundled().system_thai.has_glyphs_for("ก"));
    }

    #[test]
    fn latin_lacks_thai() {
        assert!(!FontSet::bundled().latin.has_glyphs_for("ก"));
        assert!(FontSet::bundled().latin.has_glyphs_for("Q"));
    }

    #[test]
    fn thai_for_falls_back() {
        let mut fonts = FontSet::bundled();
        fonts.thai = Some(fonts.latin.clone());
        assert_eq!(fonts.thai_for("ก").family_name(), fonts.system_thai.family_name());
        assert_eq!(fonts.thai_for("Q").family_name(), fonts.latin.family_name());
    }

    #[test]
    fn thai_for_falls_back_to_latin_for_symbols_the_thai_fonts_lack() {
        // The 2 and 3 keys type "/" and "_" in Kedmanee; Noto Sans Thai has no Latin.
        let fonts = FontSet::bundled();
        assert!(!fonts.system_thai.has_glyphs_for("/"));
        assert!(fonts.thai_for("/").has_glyphs_for("/"));
        assert!(fonts.thai_for("_").has_glyphs_for("_"));
    }

    #[test]
    fn from_bytes_rejects_garbage() {
        assert!(FontFace::from_bytes(b"not a font".to_vec(), 0).is_none());
    }
}
