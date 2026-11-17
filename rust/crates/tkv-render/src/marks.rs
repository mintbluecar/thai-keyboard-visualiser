//! Thai combining marks drawn alone, with no dotted circle, box or base
//! letter. A port of the Swift app's `GlyphDrawing.markGlyphs`.
//!
//! A font's cmap glyph for a mark can't be trusted: Apple's Thai fonts map
//! U+0E31 etc. to keyboard-display glyphs that already contain a dotted
//! circle. So the mark is shaped after a real consonant (อ), where the font
//! must use its plain attaching glyph, and only the mark's glyphs are kept.

use tiny_skia::{Color, PixmapMut, Rect, Transform};

use rustybuzz::ttf_parser::GlyphId;

use crate::font::{FontFace, FontSet};
use crate::text::{fill_glyphs, PlacedGlyph};

/// The bare glyphs that draw a mark, positioned relative to each other in
/// font units.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkGlyphs {
    pub glyphs: Vec<PlacedGlyph>,
}

/// The glyphs that draw `mark` without any base, or `None` if `font` can't.
pub fn mark_glyphs(mark: &str, font: &FontFace) -> Option<MarkGlyphs> {
    // อ first; a font that fuses consonant and mark into one ligature
    // (Thonburi) leaves no glyph for the mark, so then try U+00A0.
    ["\u{0E2D}", "\u{00A0}"].iter().find_map(|base| shaped_mark(mark, base, font))
}

/// The glyphs shaped for `mark` after `base` whose cluster falls in the
/// mark, minus any shaper-inserted dotted circle, with `<name>.key`
/// glyphs swapped for plain `<name>`. `None` if nothing usable is left, or
/// if any glyph is .notdef (a box).
fn shaped_mark(mark: &str, base: &str, font: &FontFace) -> Option<MarkGlyphs> {
    let face = font.face();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(&format!("{base}{mark}"));
    // Keep the mark in its own cluster: the default level merges marks into
    // their base's cluster (HarfBuzz `hb_buffer_set_cluster_level`).
    buffer.set_cluster_level(rustybuzz::BufferClusterLevel::Characters);
    buffer.guess_segment_properties();
    let output = rustybuzz::shape(&face, &[], buffer);
    let dotted = face.glyph_index('\u{25CC}').map(|g| g.0);

    let mut pen = 0.0;
    let mut glyphs = Vec::new();
    for (info, pos) in output.glyph_infos().iter().zip(output.glyph_positions()) {
        let id = info.glyph_id as u16;
        let in_mark = info.cluster as usize >= base.len();
        if in_mark && Some(id) != dotted {
            glyphs.push(PlacedGlyph { id: plain_glyph(&face, id), x: pen + pos.x_offset as f32, y: pos.y_offset as f32 });
        }
        pen += pos.x_advance as f32;
    }
    if glyphs.is_empty() || glyphs.iter().any(|g| g.id == 0) {
        return None;
    }
    Some(MarkGlyphs { glyphs })
}

/// `id`, or the glyph named `<name>` when `id` is a keyboard-display glyph
/// named `<name>.key` (Thonburi) with a dotted circle drawn in.
fn plain_glyph(face: &rustybuzz::Face, id: u16) -> u16 {
    let Some(name) = face.glyph_name(GlyphId(id)) else { return id };
    let Some(plain) = name.strip_suffix(".key") else { return id };
    face.glyph_index_by_name(plain).map(|g| g.0).unwrap_or(id)
}

/// The union of the glyphs' ink boxes, in font units (x0, y0, x1, y1), y up.
fn ink_bounds(font: &FontFace, glyphs: &[PlacedGlyph]) -> Option<(f32, f32, f32, f32)> {
    let face = font.face();
    glyphs
        .iter()
        .filter_map(|g| {
            let b = face.glyph_bounding_box(GlyphId(g.id))?;
            Some((g.x + b.x_min as f32, g.y + b.y_min as f32, g.x + b.x_max as f32, g.y + b.y_max as f32))
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

/// Draws `mark` with its ink centred in `rect`, in `preferred` or else the
/// system Thai font. Returns `false` (and draws nothing) if neither can.
#[allow(clippy::too_many_arguments)]
pub fn draw_mark_centred(pixmap: &mut PixmapMut, mark: &str, fonts: &FontSet, preferred: &FontFace, size: f32, rect: Rect, color: Color, transform: Transform) -> bool {
    for font in [preferred, &fonts.system_thai] {
        let Some(mark_glyphs) = mark_glyphs(mark, font) else { continue };
        let Some((x0, y0, x1, y1)) = ink_bounds(font, &mark_glyphs.glyphs) else { continue };
        let scale = size / font.face().units_per_em() as f32;
        // Put the ink's centre (font units, y up) on the rect's centre (y down).
        let origin = (
            rect.x() + rect.width() / 2.0 - (x0 + x1) / 2.0 * scale,
            rect.y() + rect.height() / 2.0 + (y0 + y1) / 2.0 * scale,
        );
        fill_glyphs(pixmap, font, &mark_glyphs.glyphs, size, origin, color, transform);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::tests::ink_box;
    use tiny_skia::Pixmap;

    fn marks() -> Vec<String> {
        let mut v = vec!['\u{0E31}'];
        v.extend('\u{0E33}'..='\u{0E3A}');
        v.extend('\u{0E47}'..='\u{0E4E}');
        v.into_iter().map(String::from).collect()
    }

    fn glyph_of(font: &FontFace, c: char) -> Option<u16> {
        font.face().glyph_index(c).map(|g| g.0)
    }

    fn assert_clean(font: &FontFace, label: &str) {
        let dotted = glyph_of(font, '\u{25CC}');
        let base = glyph_of(font, '\u{0E2D}');
        let nbsp = glyph_of(font, '\u{00A0}');
        for m in marks() {
            let g = mark_glyphs(&m, font).unwrap_or_else(|| panic!("{label}: no glyphs for {m:?}"));
            assert!(!g.glyphs.is_empty(), "{label} {m:?}");
            for pg in &g.glyphs {
                assert_ne!(Some(pg.id), dotted, "{label} {m:?} kept the dotted circle");
                assert_ne!(Some(pg.id), base, "{label} {m:?} kept the base อ");
                assert_ne!(Some(pg.id), nbsp, "{label} {m:?} kept the no-break space");
                assert_ne!(pg.id, 0, "{label} {m:?} kept .notdef (a box)");
                let name = font.face().glyph_name(rustybuzz::ttf_parser::GlyphId(pg.id)).map(str::to_string);
                assert!(!name.clone().unwrap_or_default().ends_with(".key"), "{label} {m:?} kept {name:?}");
            }
        }
    }

    #[test]
    fn every_mark_has_clean_glyphs_in_noto() {
        assert_clean(&FontSet::bundled().system_thai, "Noto Sans Thai");
    }

    #[test]
    fn latin_only_font_has_no_mark_glyphs() {
        assert_eq!(mark_glyphs("\u{0E31}", &FontSet::bundled().latin), None);
    }

    #[test]
    fn mark_in_latin_only_font_falls_back() {
        let fonts = FontSet::bundled();
        let mut p = Pixmap::new(100, 100).unwrap();
        let rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).unwrap();
        let drew = draw_mark_centred(&mut p.as_mut(), "\u{0E31}", &fonts, &fonts.latin, 28.0, rect, Color::WHITE, Transform::identity());
        assert!(drew);
        assert!(ink_box(&p).is_some());
    }

    #[test]
    fn mark_ink_centred() {
        let fonts = FontSet::bundled();
        for m in marks() {
            let mut p = Pixmap::new(100, 100).unwrap();
            let rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).unwrap();
            assert!(draw_mark_centred(&mut p.as_mut(), &m, &fonts, &fonts.system_thai, 28.0, rect, Color::WHITE, Transform::identity()));
            let (x0, y0, x1, y1) = ink_box(&p).unwrap();
            let (cx, cy) = ((x0 + x1 + 1) as f32 / 2.0, (y0 + y1 + 1) as f32 / 2.0);
            assert!((cx - 50.0).abs() <= 1.5 && (cy - 50.0).abs() <= 1.5, "{m:?} centre {:?}", (cx, cy));
        }
    }

    #[cfg(target_os = "macos")]
    fn mac_font(path: &str) -> Option<FontFace> {
        let f = FontFace::from_file(std::path::Path::new(path), 0);
        if f.is_none() {
            eprintln!("skipped: {path} not found");
        }
        f
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn thonburi_marks_are_clean() {
        for path in ["/System/Library/Fonts/Supplemental/Thonburi.ttc", "/System/Library/Fonts/ThonburiUI.ttc"] {
            if let Some(font) = mac_font(path) {
                assert_clean(&font, path);
            }
        }
    }

    /// Proves the test above can fail: Thonburi's own cmap glyph for a mark
    /// is a `.key` glyph with a dotted circle drawn in.
    #[cfg(target_os = "macos")]
    #[test]
    fn thonburi_cmap_mark_is_a_key_glyph() {
        if let Some(font) = mac_font("/System/Library/Fonts/Supplemental/Thonburi.ttc") {
            let g = glyph_of(&font, '\u{0E31}').unwrap();
            let name = font.face().glyph_name(rustybuzz::ttf_parser::GlyphId(g)).unwrap_or("").to_string();
            assert!(name.ends_with(".key"), "cmap glyph is {name:?}");
        }
    }
}
