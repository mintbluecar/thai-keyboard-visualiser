use std::path::Path;
use std::sync::Arc;

use rustybuzz::ttf_parser;

type Face<'a> = rustybuzz::Face<'a>;

self_cell::self_cell!(
    /// The font bytes and the face parsed from them, parsed once.
    struct FaceCell {
        owner: Vec<u8>,
        #[covariant]
        dependent: Face,
    }
);

/// A font face loaded from bytes (one face of a `.ttf`/`.otf`/`.ttc`).
/// Cloning shares the bytes and the parsed face.
#[derive(Clone)]
pub struct FontFace {
    cell: Arc<FaceCell>,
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
        let cell = FaceCell::try_new(data, |bytes| rustybuzz::Face::from_slice(bytes, index).ok_or(())).ok()?;
        Some(FontFace { cell: Arc::new(cell), index })
    }

    pub fn from_file(path: &Path, index: u32) -> Option<FontFace> {
        FontFace::from_bytes(std::fs::read(path).ok()?, index)
    }

    /// The face, for shaping and outlines, parsed once when loaded.
    pub fn face(&self) -> &rustybuzz::Face<'_> {
        self.cell.borrow_dependent()
    }

    /// `true` when every scalar of `text` has a glyph in this face.
    pub fn has_glyphs_for(&self, text: &str) -> bool {
        let face = self.face();
        text.chars().all(|c| face.glyph_index(c).is_some_and(|g| g.0 != 0))
    }

    /// The typographic family name, if the font names one.
    pub fn family_name(&self) -> Option<String> {
        let face = ttf_parser::Face::parse(self.cell.borrow_owner(), self.index).ok()?;
        face.names()
            .into_iter()
            .filter(|n| n.name_id == ttf_parser::name_id::TYPOGRAPHIC_FAMILY || n.name_id == ttf_parser::name_id::FAMILY)
            .find_map(|n| name_text(&n))
    }
}

/// A name record as text. Unicode records decode through ttf-parser; an
/// ASCII Macintosh Roman record (Apple's Thonburi has only these) is read
/// as ASCII, which covers PostScript names (printable ASCII by the OpenType
/// spec, name ID 6) and Latin family names.
fn name_text(name: &ttf_parser::name::Name) -> Option<String> {
    name.to_string().or_else(|| {
        (name.platform_id == ttf_parser::PlatformId::Macintosh && name.encoding_id == 0 && name.name.is_ascii())
            .then(|| String::from_utf8_lossy(name.name).into_owned())
    })
}

/// The index of the face in `data` (a single font or a collection) whose
/// PostScript name (name ID 6) is `postscript_name`.
pub fn face_index_for_postscript(data: &[u8], postscript_name: &str) -> Option<u32> {
    let count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    (0..count).find(|&index| {
        ttf_parser::Face::parse(data, index).is_ok_and(|face| {
            face.names().into_iter().any(|n| {
                n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME && name_text(&n).as_deref() == Some(postscript_name)
            })
        })
    })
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

    fn postscript_name(data: &[u8], index: u32) -> String {
        let face = ttf_parser::Face::parse(data, index).unwrap();
        face.names().into_iter().find(|n| n.name_id == ttf_parser::name_id::POST_SCRIPT_NAME)
            .and_then(|n| name_text(&n)).unwrap()
    }

    #[test]
    fn face_is_parsed_once() {
        let font = FontSet::bundled().system_thai;
        assert!(std::ptr::eq(font.face(), font.face()));
        let copy = font.clone();
        assert!(std::ptr::eq(font.face(), copy.face()), "clones share the parsed face");
    }

    #[test]
    fn face_index_for_bundled_font_is_zero() {
        let data = include_bytes!("../fonts/NotoSansThai-Regular.ttf");
        let name = postscript_name(data, 0);
        assert_eq!(face_index_for_postscript(data, &name), Some(0));
        assert_eq!(face_index_for_postscript(data, "NoSuchFont"), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn face_index_in_thonburi_collection() {
        let data = std::fs::read("/System/Library/Fonts/Supplemental/Thonburi.ttc").unwrap();
        let count = ttf_parser::fonts_in_collection(&data).unwrap();
        assert!(count > 1);
        for index in 0..count {
            assert_eq!(face_index_for_postscript(&data, &postscript_name(&data, index)), Some(index));
        }
    }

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
