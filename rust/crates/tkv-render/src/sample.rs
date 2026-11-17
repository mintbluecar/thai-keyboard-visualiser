//! The Settings window's font sample: "ก ข ค ั ี ่ ้", drawn the way the
//! keyboard draws labels, so its marks are clean too.

use tiny_skia::{Color, Pixmap, Rect, Transform};

use crate::font::FontSet;
use crate::text::draw_label;

/// The characters in the sample: three consonants, then four marks.
pub const SAMPLE_ITEMS: [&str; 7] = ["ก", "ข", "ค", "\u{0E31}", "\u{0E35}", "\u{0E48}", "\u{0E49}"];

/// The sample at `width` × `height` pixels on a transparent background:
/// each item at 28 points × `scale`, centred in its own equal-width cell.
pub fn render_font_sample(fonts: &FontSet, width: u32, height: u32, scale: f32, color: Color) -> Pixmap {
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("non-zero size");
    let cell = pixmap.width() as f32 / SAMPLE_ITEMS.len() as f32;
    let h = pixmap.height() as f32;
    for (i, item) in SAMPLE_ITEMS.iter().enumerate() {
        if let Some(rect) = Rect::from_xywh(i as f32 * cell, 0.0, cell, h) {
            draw_label(&mut pixmap.as_mut(), item, fonts, 28.0 * scale, rect, color, Transform::identity());
        }
    }
    pixmap
}

/// The pixels as straight (not premultiplied) RGBA bytes, as image
/// toolkits such as Slint expect.
pub fn to_straight_rgba(p: &Pixmap) -> Vec<u8> {
    p.pixels()
        .iter()
        .flat_map(|px| {
            let c = px.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::FontSet;
    use tiny_skia::{Color, Pixmap};

    fn ink_in(p: &Pixmap, x0: u32, x1: u32) -> usize {
        let mut n = 0;
        for y in 0..p.height() {
            for x in x0..x1 {
                if p.pixel(x, y).unwrap().alpha() > 64 {
                    n += 1;
                }
            }
        }
        n
    }

    fn cells(p: &Pixmap) -> Vec<usize> {
        let w = p.width() / SAMPLE_ITEMS.len() as u32;
        (0..SAMPLE_ITEMS.len() as u32).map(|i| ink_in(p, i * w, (i + 1) * w)).collect()
    }

    #[test]
    fn sample_has_ink_in_every_cell() {
        let p = render_font_sample(&FontSet::bundled(), 420, 44, 1.0, Color::BLACK);
        assert_eq!((p.width(), p.height()), (420, 44));
        for (i, ink) in cells(&p).into_iter().enumerate() {
            assert!(ink > 0, "cell {i} ({}) is empty", SAMPLE_ITEMS[i]);
        }
    }

    #[test]
    fn sample_marks_draw_no_dotted_circle() {
        let p = render_font_sample(&FontSet::bundled(), 420, 44, 1.0, Color::BLACK);
        let ink = cells(&p);
        for i in 3..7 {
            assert!(ink[i] < ink[0], "mark cell {i} has {} ink, ก has {}", ink[i], ink[0]);
        }
    }

    #[test]
    fn straight_rgba_undoes_premultiply() {
        let mut p = Pixmap::new(1, 1).unwrap();
        p.fill(Color::from_rgba8(255, 0, 0, 128));
        let rgba = to_straight_rgba(&p);
        assert_eq!(rgba.len(), 4);
        assert!(rgba[0] >= 254 && rgba[1] == 0 && rgba[2] == 0 && rgba[3].abs_diff(128) <= 1, "{rgba:?}");
    }
}
