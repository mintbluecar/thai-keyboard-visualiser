//! The keyboard drawing: panel, keys, labels, held-key colours and the ×.
//! A port of the Swift app's `KeyboardView`, in y-down design points
//! scaled uniformly to the requested pixel width.

use std::collections::BTreeSet;

use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
use tkv_core::{DisplayMode, Geometry, Key, KeyKind, KeySpec, LabelTable};

use crate::font::FontSet;
use crate::text::{draw_centred, draw_label, draw_line};

/// Colours from the approved mockup.
mod colour {
    use tiny_skia::Color;
    fn rgb(hex: u32) -> Color {
        Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
    }
    pub fn panel() -> Color {
        rgb(0x1e1e22)
    }
    pub fn key() -> Color {
        rgb(0x3a3a40)
    }
    pub fn held() -> Color {
        rgb(0xe8a23a)
    }
    pub fn shift_on() -> Color {
        rgb(0x5a6cff)
    }
    pub fn text() -> Color {
        rgb(0xf2f2f2)
    }
    pub fn held_text() -> Color {
        rgb(0x111111)
    }
    pub fn corner() -> Color {
        rgb(0x7cc4ff)
    }
    pub fn held_corner() -> Color {
        rgb(0x2a2a2a)
    }
    pub fn modifier() -> Color {
        rgb(0xaaaaaa)
    }
    pub fn white() -> Color {
        rgb(0xffffff)
    }
}

// Proportions at scale 1 (design points).
const KEY: f32 = 58.0;
const GAP: f32 = 6.0;
const PADDING: f32 = 12.0;
const KEY_RADIUS: f32 = 8.0;
const PANEL_RADIUS: f32 = 14.0;
const THAI_SIZE: f32 = 28.0;
const THAI_NUDGE: f32 = 8.0;
const CORNER_SIZE: f32 = 14.0;
const CORNER_INSET: (f32, f32) = (6.0, 4.0);
const MODIFIER_SIZE: f32 = 12.0;
/// The × floats in a transparent margin above and right of the keyboard.
const OVERHANG: f32 = 18.0;
const CLOSE_SIZE: f32 = 16.0;

/// Everything that changes what the keyboard looks like.
pub struct KeyboardState<'a> {
    pub geometry: &'a Geometry,
    /// `None` draws character keys with only the blue US letters.
    pub labels: Option<&'a LabelTable>,
    pub mode: DisplayMode,
    pub pressed: &'a BTreeSet<Key>,
    pub shift_held: bool,
    /// The × shows while the pointer is over the keyboard.
    pub show_close: bool,
}

/// The keyboard alone at scale 1: keys, gaps and padding.
pub fn keyboard_size(g: &Geometry) -> (f32, f32) {
    let span = |units: f32| units * KEY + (units - 1.0) * GAP + 2.0 * PADDING;
    (span(g.unit_width), span(g.unit_height))
}

/// The whole window at scale 1: the keyboard plus the overhang.
pub fn design_size(g: &Geometry) -> (f32, f32) {
    let (w, h) = keyboard_size(g);
    (w + OVERHANG, h + OVERHANG)
}

/// Window width / height.
pub fn aspect(g: &Geometry) -> f64 {
    let (w, h) = design_size(g);
    w as f64 / h as f64
}

/// Where the × is, in pixels at `pixel_width`, for hit testing.
pub fn close_button_rect(g: &Geometry, pixel_width: u32) -> Rect {
    let scale = scale_for(g, pixel_width);
    let (cx, cy) = close_centre(g);
    let side = CLOSE_SIZE * scale;
    Rect::from_xywh(cx * scale - side / 2.0, cy * scale - side / 2.0, side, side).expect("positive size")
}

/// The opaque keyboard area in pixels; the rest of the window is click-through.
pub fn keyboard_rect(g: &Geometry, pixel_width: u32) -> Rect {
    let scale = scale_for(g, pixel_width);
    let (w, h) = keyboard_size(g);
    Rect::from_xywh(0.0, OVERHANG * scale, w * scale, h * scale).expect("positive size")
}

/// Renders the keyboard `pixel_width` wide (height from `aspect`), as
/// premultiplied RGBA.
pub fn render(state: &KeyboardState, fonts: &FontSet, pixel_width: u32) -> Pixmap {
    let g = state.geometry;
    let width = pixel_width.max(1);
    let height = ((width as f64 / aspect(g)).round() as u32).max(1);
    let mut pixmap = Pixmap::new(width, height).expect("non-zero size");
    let t = Transform::from_scale(scale_for(g, width), scale_for(g, width));
    let mut canvas = pixmap.as_mut();

    let (board_w, board_h) = keyboard_size(g);
    fill_rounded(&mut canvas, Rect::from_xywh(0.0, OVERHANG, board_w, board_h).unwrap(), PANEL_RADIUS, colour::panel(), t);
    for key in &g.keys {
        draw_key(&mut canvas, key, state, fonts, t);
    }
    if state.show_close {
        draw_close(&mut canvas, close_centre(g), t);
    }
    pixmap
}

fn scale_for(g: &Geometry, pixel_width: u32) -> f32 {
    pixel_width as f32 / design_size(g).0
}

fn close_centre(g: &Geometry) -> (f32, f32) {
    (keyboard_size(g).0 + OVERHANG / 2.0, OVERHANG / 2.0)
}

/// A key's rect in design points. A key `w` units wide covers `w` keys and
/// the `w - 1` gaps between them.
fn key_rect(key: &KeySpec) -> Rect {
    let pitch = KEY + GAP;
    Rect::from_xywh(
        PADDING + key.rect.x * pitch,
        OVERHANG + PADDING + key.rect.y * pitch,
        key.rect.w * pitch - GAP,
        key.rect.h * pitch - GAP,
    )
    .expect("positive size")
}

fn draw_key(canvas: &mut tiny_skia::PixmapMut, key: &KeySpec, state: &KeyboardState, fonts: &FontSet, t: Transform) {
    let rect = key_rect(key);
    let held = state.pressed.contains(&key.key);
    let shift_on = state.shift_held && matches!(key.key, Key::ShiftLeft | Key::ShiftRight);
    let fill = if held { colour::held() } else if shift_on { colour::shift_on() } else { colour::key() };
    fill_rounded(canvas, rect, KEY_RADIUS, fill, t);

    match key.kind {
        KeyKind::Modifier(label) => {
            let ink = if held { colour::held_text() } else if shift_on { colour::white() } else { colour::modifier() };
            match arrow_direction(label) {
                Some(direction) => draw_arrow(canvas, direction, rect, ink, t),
                None => draw_centred(canvas, label, &fonts.latin, MODIFIER_SIZE, rect, ink, t),
            }
        }
        KeyKind::Character => {
            let centre = centre_label(state, key.key);
            if !centre.is_empty() {
                // Centre below a top strip of THAI_NUDGE, leaving room for the corner letter.
                let text_rect = Rect::from_xywh(rect.x(), rect.y() + THAI_NUDGE, rect.width(), rect.height() - THAI_NUDGE).unwrap();
                draw_label(canvas, centre, fonts, THAI_SIZE, text_rect, if held { colour::held_text() } else { colour::text() }, t);
            }
            let corner = key.key.us_legend().unwrap_or("");
            // Showing what Caps Lock types: don't repeat a letter the centre already shows.
            let hide_corner = matches!(state.mode, DisplayMode::CapsOutput(_)) && corner.to_lowercase() == centre.to_lowercase();
            if !hide_corner {
                let ink = if held { colour::held_corner() } else { colour::corner() };
                draw_line(canvas, corner, &fonts.latin_bold, CORNER_SIZE, (rect.x() + CORNER_INSET.0, rect.y() + CORNER_INSET.1), ink, t);
            }
        }
    }
}

fn centre_label<'a>(state: &'a KeyboardState, key: Key) -> &'a str {
    match (state.labels, state.mode) {
        (Some(labels), DisplayMode::Thai(s) | DisplayMode::CapsOutput(s)) => labels.label(key, s),
        _ => "",
    }
}

/// The arrow keys' labels (◀ ▲ ▼ ▶) as a direction (dx, dy), since the
/// bundled Latin font has no arrow glyphs.
fn arrow_direction(label: &str) -> Option<(f32, f32)> {
    match label {
        "◀" => Some((-1.0, 0.0)),
        "▶" => Some((1.0, 0.0)),
        "▲" => Some((0.0, -1.0)),
        "▼" => Some((0.0, 1.0)),
        _ => None,
    }
}

/// A small filled triangle pointing in `(dx, dy)`, centred in `rect`, the
/// size of a 12 pt ▲.
fn draw_arrow(canvas: &mut tiny_skia::PixmapMut, (dx, dy): (f32, f32), rect: Rect, color: Color, t: Transform) {
    const HALF_BASE: f32 = 4.5;
    const HALF_HEIGHT: f32 = 3.5;
    let (cx, cy) = (rect.x() + rect.width() / 2.0, rect.y() + rect.height() / 2.0);
    // Tip ahead of the centre; base behind it, perpendicular to the direction.
    let tip = (cx + dx * HALF_HEIGHT, cy + dy * HALF_HEIGHT);
    let back = (cx - dx * HALF_HEIGHT, cy - dy * HALF_HEIGHT);
    let (px, py) = (-dy * HALF_BASE, dx * HALF_BASE);
    let mut pb = PathBuilder::new();
    pb.move_to(tip.0, tip.1);
    pb.line_to(back.0 + px, back.1 + py);
    pb.line_to(back.0 - px, back.1 - py);
    pb.close();
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    canvas.fill_path(&pb.finish().expect("triangle"), &paint, FillRule::Winding, t, None);
}

/// A light × with a dark halo so it reads over any background.
fn draw_close(canvas: &mut tiny_skia::PixmapMut, (cx, cy): (f32, f32), t: Transform) {
    let half = CLOSE_SIZE * 0.65 / 2.0;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - half, cy - half);
    pb.line_to(cx + half, cy + half);
    pb.move_to(cx + half, cy - half);
    pb.line_to(cx - half, cy + half);
    let path = pb.finish().expect("two lines");
    for (color, width) in [(Color::from_rgba8(0, 0, 0, 204), 4.0), (colour::modifier(), 2.0)] {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Default::default() };
        canvas.stroke_path(&path, &paint, &stroke, t, None);
    }
}

fn fill_rounded(canvas: &mut tiny_skia::PixmapMut, r: Rect, radius: f32, color: Color, t: Transform) {
    // Cubic approximation of a quarter circle.
    const K: f32 = 0.552_284_8;
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0);
    let c = rad * K;
    let (l, top, rt, b) = (r.left(), r.top(), r.right(), r.bottom());
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, top);
    pb.line_to(rt - rad, top);
    pb.cubic_to(rt - rad + c, top, rt, top + rad - c, rt, top + rad);
    pb.line_to(rt, b - rad);
    pb.cubic_to(rt, b - rad + c, rt - rad + c, b, rt - rad, b);
    pb.line_to(l + rad, b);
    pb.cubic_to(l + rad - c, b, l, b - rad + c, l, b - rad);
    pb.line_to(l, top + rad);
    pb.cubic_to(l, top + rad - c, l + rad - c, top, l + rad, top);
    pb.close();
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    canvas.fill_path(&pb.finish().expect("closed path"), &paint, FillRule::Winding, t, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tkv_core::{KeyState, KeyTranslator};

    struct Fake(HashMap<(Key, KeyState), &'static str>);
    impl KeyTranslator for Fake {
        fn characters(&self, key: Key, state: KeyState) -> String {
            self.0.get(&(key, state)).copied().unwrap_or("").into()
        }
    }

    fn labels(entries: &[(Key, KeyState, &'static str)]) -> LabelTable {
        let map = entries.iter().map(|(k, s, l)| ((*k, *s), *l)).collect();
        LabelTable::new(&Fake(map), &[Key::Q, Key::W])
    }

    /// Unit rect of `key`, in design points (y down, window coordinates).
    fn key_rect(g: &Geometry, key: Key) -> (f32, f32, f32, f32) {
        let k = g.keys.iter().find(|k| k.key == key).unwrap();
        let pitch = KEY + GAP;
        (PADDING + k.rect.x * pitch, OVERHANG + PADDING + k.rect.y * pitch, k.rect.w * pitch - GAP, k.rect.h * pitch - GAP)
    }

    fn rgba(p: &Pixmap, x: f32, y: f32) -> (u8, u8, u8, u8) {
        let c = p.pixel(x as u32, y as u32).unwrap();
        (c.red(), c.green(), c.blue(), c.alpha())
    }

    fn close_to(a: (u8, u8, u8, u8), hex: u32) -> bool {
        let e = ((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        a.3 == 255 && a.0.abs_diff(e.0) <= 2 && a.1.abs_diff(e.1) <= 2 && a.2.abs_diff(e.2) <= 2
    }

    fn draw(g: &Geometry, labels: Option<&LabelTable>, mode: DisplayMode, pressed: &[Key], shift: bool, close: bool) -> Pixmap {
        let pressed: BTreeSet<Key> = pressed.iter().copied().collect();
        let state = KeyboardState { geometry: g, labels, mode, pressed: &pressed, shift_held: shift, show_close: close };
        render(&state, &FontSet::bundled(), design_size(g).0 as u32)
    }

    fn count_in(p: &Pixmap, (x, y, w, h): (f32, f32, f32, f32), pred: impl Fn((u8, u8, u8, u8)) -> bool) -> usize {
        let mut n = 0;
        for yy in y as u32..(y + h) as u32 {
            for xx in x as u32..(x + w) as u32 {
                if pred(rgba(p, xx as f32, yy as f32)) {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn design_size_macbook() {
        let g = Geometry::macbook_ansi();
        assert_eq!(keyboard_size(&g), (946.0, 338.0));
        assert_eq!(design_size(&g), (964.0, 356.0));
    }

    #[test]
    fn design_size_pc75() {
        let g = Geometry::pc75_main_block();
        assert_eq!(keyboard_size(&g), (978.0, 338.0));
        assert_eq!(design_size(&g), (996.0, 356.0));
        assert!((aspect(&g) - 996.0 / 356.0).abs() < 1e-9);
    }

    #[test]
    fn overhang_is_transparent() {
        let g = Geometry::pc75_main_block();
        let p = draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[], false, false);
        let (w, h) = design_size(&g);
        assert!(close_to(rgba(&p, 978.0 / 2.0, h - 2.0), 0x1e1e22));
        assert_eq!(rgba(&p, w - 2.0, 2.0).3, 0);
        assert_eq!(rgba(&p, w - 2.0, h - 2.0).3, 0);
        assert_eq!(rgba(&p, 2.0, 2.0).3, 0);
    }

    #[test]
    fn idle_key_is_key_colour() {
        let g = Geometry::pc75_main_block();
        let p = draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[], false, false);
        let (x, y, w, h) = key_rect(&g, Key::Q);
        assert!(close_to(rgba(&p, x + w / 2.0, y + h - 3.0), 0x3a3a40));
    }

    #[test]
    fn held_key_is_amber() {
        let g = Geometry::pc75_main_block();
        let p = draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[Key::Q], false, false);
        let (x, y, w, h) = key_rect(&g, Key::Q);
        assert!(close_to(rgba(&p, x + w / 2.0, y + h - 3.0), 0xe8a23a));
    }

    #[test]
    fn shift_lights_both_shifts() {
        for g in [Geometry::pc75_main_block(), Geometry::macbook_ansi()] {
            let p = draw(&g, None, DisplayMode::Thai(KeyState::Shift), &[], true, false);
            for key in [Key::ShiftLeft, Key::ShiftRight] {
                let (x, y, _, h) = key_rect(&g, key);
                assert!(close_to(rgba(&p, x + 4.0, y + h / 2.0), 0x5a6cff), "{key:?}");
            }
        }
    }

    #[test]
    fn thai_label_drawn_in_text_colour() {
        let g = Geometry::pc75_main_block();
        let t = labels(&[(Key::Q, KeyState::Plain, "ก")]);
        let p = draw(&g, Some(&t), DisplayMode::Thai(KeyState::Plain), &[], false, false);
        assert!(count_in(&p, key_rect(&g, Key::Q), |c| close_to(c, 0xf2f2f2)) > 10);
    }

    #[test]
    fn hidden_for_caps_draws_no_centre_labels() {
        let g = Geometry::pc75_main_block();
        let t = labels(&[(Key::Q, KeyState::Plain, "ก"), (Key::Q, KeyState::Caps, "q")]);
        let p = draw(&g, Some(&t), DisplayMode::HiddenForCaps, &[], false, false);
        assert_eq!(count_in(&p, key_rect(&g, Key::Q), |c| close_to(c, 0xf2f2f2)), 0);
    }

    #[test]
    fn corner_letter_is_blue() {
        let g = Geometry::pc75_main_block();
        let p = draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[], false, false);
        let (x, y, _, _) = key_rect(&g, Key::Q);
        assert!(count_in(&p, (x, y, 22.0, 22.0), |c| close_to(c, 0x7cc4ff)) > 5);
    }

    #[test]
    fn caps_output_hides_matching_corner() {
        let g = Geometry::pc75_main_block();
        let t = labels(&[(Key::Q, KeyState::Caps, "q"), (Key::W, KeyState::Caps, "ไ")]);
        let p = draw(&g, Some(&t), DisplayMode::CapsOutput(KeyState::Caps), &[], false, false);
        let blue = |c: (u8, u8, u8, u8)| c.2 > 200 && c.0 < 160;
        let (x, y, _, _) = key_rect(&g, Key::Q);
        assert_eq!(count_in(&p, (x, y, 22.0, 22.0), blue), 0);
        let (x, y, _, _) = key_rect(&g, Key::W);
        assert!(count_in(&p, (x, y, 22.0, 22.0), blue) > 5);
    }

    #[test]
    fn close_button_only_when_asked() {
        let g = Geometry::pc75_main_block();
        let r = close_button_rect(&g, design_size(&g).0 as u32);
        let area = (r.x(), r.y(), r.width(), r.height());
        let grey = |c: (u8, u8, u8, u8)| c.3 > 0 && c.0 > 120;
        assert_eq!(count_in(&draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[], false, false), area, grey), 0);
        assert!(count_in(&draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[], false, true), area, grey) > 5);
    }

    #[test]
    fn hit_rects_scale_with_width() {
        let g = Geometry::macbook_ansi();
        let k = keyboard_rect(&g, 482);
        assert!((k.width() - 473.0).abs() < 0.01 && (k.y() - 9.0).abs() < 0.01, "{k:?}");
        let c = close_button_rect(&g, 482);
        assert!((c.x() + c.width() / 2.0 - (946.0 + 9.0) / 2.0).abs() < 0.01, "{c:?}");
    }

    #[test]
    fn mac_arrow_keys_draw_triangles_not_boxes() {
        assert!(!FontSet::bundled().latin.has_glyphs_for("▲"), "if the font gains arrows, revisit");
        let g = Geometry::macbook_ansi();
        let p = draw(&g, None, DisplayMode::Thai(KeyState::Plain), &[], false, false);
        let (x, y, w, h) = key_rect(&g, Key::ArrowUp);
        let grey = |c: (u8, u8, u8, u8)| c.0 > 120 && c.0.abs_diff(c.2) < 10;
        let rows: Vec<usize> = (y as u32..(y + h) as u32)
            .map(|yy| count_in(&p, (x, yy as f32, w, 1.0), grey))
            .filter(|&n| n > 0)
            .collect();
        assert!(rows.len() >= 3, "no ink: {rows:?}");
        assert!(rows.first().unwrap() < rows.last().unwrap(), "▲ should widen downward: {rows:?}");
    }

    #[test]
    fn renders_at_min_width() {
        let g = Geometry::pc75_main_block();
        let state = KeyboardState {
            geometry: &g, labels: None, mode: DisplayMode::Thai(KeyState::Plain),
            pressed: &BTreeSet::new(), shift_held: false, show_close: true,
        };
        let p = render(&state, &FontSet::bundled(), 360);
        assert_eq!(p.width(), 360);
        assert_eq!(p.height(), (360.0 / aspect(&g)).round() as u32);
    }

    #[test]
    fn renders_multi_char_label() {
        let g = Geometry::pc75_main_block();
        let t = labels(&[(Key::Q, KeyState::Plain, "ab")]);
        let p = draw(&g, Some(&t), DisplayMode::Thai(KeyState::Plain), &[], false, false);
        assert!(count_in(&p, key_rect(&g, Key::Q), |c| close_to(c, 0xf2f2f2)) > 10);
    }
}
