//! Shaped text drawn from glyph outlines.

use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};

use crate::font::FontFace;

/// A glyph and its pen position, in font units relative to the origin
/// (x right, y up, as fonts measure).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub id: u16,
    pub x: f32,
    pub y: f32,
}

/// Shapes `text` with `font`; returns the glyphs and the total advance,
/// both in font units.
pub fn shape(font: &FontFace, text: &str) -> (Vec<PlacedGlyph>, f32) {
    let face = font.face();
    let mut buffer = rustybuzz::UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let output = rustybuzz::shape(&face, &[], buffer);
    let mut pen = 0.0;
    let glyphs = output
        .glyph_infos()
        .iter()
        .zip(output.glyph_positions())
        .map(|(info, pos)| {
            let g = PlacedGlyph {
                id: info.glyph_id as u16,
                x: pen + pos.x_offset as f32,
                y: pos.y_offset as f32,
            };
            pen += pos.x_advance as f32;
            g
        })
        .collect();
    (glyphs, pen)
}

/// Fills `glyphs` (font units, relative) with the pen origin at `origin`
/// (pixels before `transform`, y down) at `size` points per em.
#[allow(clippy::too_many_arguments)]
pub fn fill_glyphs(pixmap: &mut PixmapMut, font: &FontFace, glyphs: &[PlacedGlyph], size: f32, origin: (f32, f32), color: Color, transform: Transform) {
    let face = font.face();
    let scale = size / face.units_per_em() as f32;
    let mut builder = PathBuilder::new();
    for g in glyphs {
        let mut outline = Outline {
            builder: &mut builder,
            scale,
            x: origin.0 + g.x * scale,
            y: origin.1 - g.y * scale,
        };
        face.outline_glyph(GlyphId(g.id), &mut outline);
    }
    let Some(path) = builder.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    pixmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
}

/// Ascent and descent (both positive) at `size`.
pub fn ascent_descent(font: &FontFace, size: f32) -> (f32, f32) {
    let face = font.face();
    let scale = size / face.units_per_em() as f32;
    (face.ascender() as f32 * scale, -(face.descender() as f32) * scale)
}

/// Converts font outlines (y up) into a tiny-skia path (y down).
struct Outline<'a> {
    builder: &'a mut PathBuilder,
    scale: f32,
    x: f32,
    y: f32,
}

impl Outline<'_> {
    fn p(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.builder.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.p(x, y);
        self.builder.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.p(x1, y1);
        let (x, y) = self.p(x, y);
        self.builder.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.p(x1, y1);
        let (x2, y2) = self.p(x2, y2);
        let (x, y) = self.p(x, y);
        self.builder.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.builder.close();
    }
}

/// Draws `text` centred on its typographic bounds in `rect` (the y-down
/// equivalent of the Swift app's `CTLine` maths).
#[allow(clippy::too_many_arguments)]
pub fn draw_centred(pixmap: &mut PixmapMut, text: &str, font: &FontFace, size: f32, rect: Rect, color: Color, transform: Transform) {
    if text.is_empty() {
        return;
    }
    let (glyphs, advance) = shape(font, text);
    let scale = size / font.face().units_per_em() as f32;
    let (ascent, descent) = ascent_descent(font, size);
    let x = rect.x() + rect.width() / 2.0 - advance * scale / 2.0;
    let baseline = rect.y() + rect.height() / 2.0 + (ascent - descent) / 2.0;
    fill_glyphs(pixmap, font, &glyphs, size, (x, baseline), color, transform);
}

/// Draws `text` as one line whose ascent line touches `top_left.1`,
/// starting at `top_left.0`.
#[allow(clippy::too_many_arguments)]
pub fn draw_line(pixmap: &mut PixmapMut, text: &str, font: &FontFace, size: f32, top_left: (f32, f32), color: Color, transform: Transform) {
    if text.is_empty() {
        return;
    }
    let (glyphs, _) = shape(font, text);
    let (ascent, _) = ascent_descent(font, size);
    fill_glyphs(pixmap, font, &glyphs, size, (top_left.0, top_left.1 + ascent), color, transform);
}

/// Draws a key's Thai label centred in `rect`: the chosen Thai font when it
/// can draw every scalar, else the system Thai font. A lone combining mark
/// is drawn bare (see `marks`), never with a dotted circle or box.
#[allow(clippy::too_many_arguments)]
pub fn draw_label(pixmap: &mut PixmapMut, text: &str, fonts: &crate::font::FontSet, size: f32, rect: Rect, color: Color, transform: Transform) {
    let font = fonts.thai_for(text);
    if tkv_core::is_combining_mark(text) {
        crate::marks::draw_mark_centred(pixmap, text, fonts, font, size, rect, color, transform);
    } else {
        draw_centred(pixmap, text, font, size, rect, color, transform);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::font::FontSet;
    use tiny_skia::Pixmap;

    /// The bounding box (x0, y0, x1, y1) of every pixel with any alpha.
    pub(crate) fn ink_box(p: &Pixmap) -> Option<(u32, u32, u32, u32)> {
        let mut b: Option<(u32, u32, u32, u32)> = None;
        for y in 0..p.height() {
            for x in 0..p.width() {
                if p.pixel(x, y).unwrap().alpha() > 0 {
                    b = Some(match b {
                        None => (x, y, x, y),
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    });
                }
            }
        }
        b
    }

    #[test]
    fn draw_centred_inks_inside_rect() {
        let fonts = FontSet::bundled();
        let mut p = Pixmap::new(100, 100).unwrap();
        let rect = Rect::from_xywh(20.0, 20.0, 60.0, 60.0).unwrap();
        draw_centred(&mut p.as_mut(), "ก", &fonts.system_thai, 28.0, rect, Color::WHITE, Transform::identity());
        let (x0, y0, x1, y1) = ink_box(&p).expect("something drawn");
        assert!(x0 >= 18 && y0 >= 18 && x1 <= 82 && y1 <= 82, "{:?}", (x0, y0, x1, y1));
        let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
        assert!((cx - 50.0).abs() < 4.0 && (cy - 50.0).abs() < 8.0, "centre {:?}", (cx, cy));
    }

    #[test]
    fn draw_line_top_touches() {
        let fonts = FontSet::bundled();
        let mut p = Pixmap::new(100, 100).unwrap();
        draw_line(&mut p.as_mut(), "A", &fonts.latin_bold, 14.0, (10.0, 10.0), Color::WHITE, Transform::identity());
        let (x0, y0, _, y1) = ink_box(&p).expect("something drawn");
        assert!(y0 >= 10 && y1 <= 30, "{:?}", (y0, y1));
        assert!((9..=13).contains(&x0), "x0 {x0}");
    }

    fn render(f: impl Fn(&mut PixmapMut)) -> Pixmap {
        let mut p = Pixmap::new(100, 100).unwrap();
        f(&mut p.as_mut());
        p
    }

    #[test]
    fn draw_label_routes_marks_to_bare_mark_drawing() {
        let mut fonts = FontSet::bundled();
        fonts.thai = Some(fonts.latin.clone());
        let rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).unwrap();
        let t = Transform::identity();
        let via_label = render(|p| draw_label(p, "\u{0E31}", &fonts, 28.0, rect, Color::WHITE, t));
        let via_mark = render(|p| {
            crate::marks::draw_mark_centred(p, "\u{0E31}", &fonts, &fonts.system_thai, 28.0, rect, Color::WHITE, t);
        });
        assert!(ink_box(&via_label).is_some());
        assert_eq!(via_label.data(), via_mark.data());
    }

    #[test]
    fn draw_label_uses_thai_for() {
        let mut fonts = FontSet::bundled();
        fonts.thai = Some(fonts.latin.clone());
        let rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).unwrap();
        let t = Transform::identity();
        let via_label = render(|p| draw_label(p, "ก", &fonts, 28.0, rect, Color::WHITE, t));
        let direct = render(|p| draw_centred(p, "ก", &fonts.system_thai, 28.0, rect, Color::WHITE, t));
        assert_eq!(via_label.data(), direct.data());
    }

    #[test]
    fn transform_scales_drawing() {
        let fonts = FontSet::bundled();
        let mut p = Pixmap::new(200, 200).unwrap();
        let rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0).unwrap();
        draw_centred(&mut p.as_mut(), "ก", &fonts.system_thai, 28.0, rect, Color::WHITE, Transform::from_scale(2.0, 2.0));
        let (x0, _, x1, _) = ink_box(&p).unwrap();
        assert!(((x0 + x1) as f32 / 2.0 - 100.0).abs() < 6.0);
    }
}
