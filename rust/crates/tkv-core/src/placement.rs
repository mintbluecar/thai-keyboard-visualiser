//! Default frame, snapping, resizing and clamping maths for the keyboard
//! window. `visible` is always the screen's usable area (no menu bar,
//! Dock or taskbar), in top-left coordinates.

use crate::rect::Rect;

/// An edge or corner of the visible screen area to snap to.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SnapTarget {
    Top,
    Bottom,
    Left,
    Right,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl SnapTarget {
    pub const ALL: [SnapTarget; 8] = [
        SnapTarget::Top, SnapTarget::Bottom, SnapTarget::Left, SnapTarget::Right,
        SnapTarget::TopLeft, SnapTarget::TopRight, SnapTarget::BottomLeft, SnapTarget::BottomRight,
    ];
}

/// One screen: its whole frame and the part windows may use.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ScreenInfo {
    pub frame: Rect,
    pub visible: Rect,
}

/// The visible area used when no screen is known, as Swift's fallback.
pub const FALLBACK_VISIBLE: Rect = Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 };

/// The visible area of the screen containing `frame`'s centre; else the
/// first (main) screen's; else `FALLBACK_VISIBLE`. As Swift's
/// `AppController.visibleFrame(containing:)`.
pub fn visible_frame_containing(screens: &[ScreenInfo], frame: Option<Rect>) -> Rect {
    let fallback = screens.first().map_or(FALLBACK_VISIBLE, |s| s.visible);
    let Some(frame) = frame else { return fallback };
    let (cx, cy) = (frame.x + frame.w / 2.0, frame.y + frame.h / 2.0);
    screens
        .iter()
        .find(|s| cx >= s.frame.x && cx < s.frame.x + s.frame.w && cy >= s.frame.y && cy < s.frame.y + s.frame.h)
        .map_or(fallback, |s| s.visible)
}

/// Gap kept between the window and the edge of the visible area.
pub const MARGIN: f64 = 12.0;
/// The narrowest the window may shrink to.
pub const MIN_WIDTH: f64 = 360.0;

/// Bottom-centre of `visible`, 60% of its width; `aspect` is width / height.
pub fn default_frame(visible: Rect, aspect: f64) -> Rect {
    let w = visible.w * 0.6;
    let h = w / aspect;
    Rect::new(visible.mid_x() - w / 2.0, visible.max_y() - MARGIN - h, w, h)
}

/// `frame` moved to `to`, keeping its size. An edge centres the frame along
/// the other axis; a corner pins both.
pub fn snapped(frame: Rect, to: SnapTarget, visible: Rect) -> Rect {
    let centre_x = visible.mid_x() - frame.w / 2.0;
    let centre_y = visible.mid_y() - frame.h / 2.0;
    let left = visible.x + MARGIN;
    let right = visible.max_x() - MARGIN - frame.w;
    let top = visible.y + MARGIN;
    let bottom = visible.max_y() - MARGIN - frame.h;
    let (x, y) = match to {
        SnapTarget::Top => (centre_x, top),
        SnapTarget::Bottom => (centre_x, bottom),
        SnapTarget::Left => (left, centre_y),
        SnapTarget::Right => (right, centre_y),
        SnapTarget::TopLeft => (left, top),
        SnapTarget::TopRight => (right, top),
        SnapTarget::BottomLeft => (left, bottom),
        SnapTarget::BottomRight => (right, bottom),
    };
    Rect::new(x, y, frame.w, frame.h)
}

/// `frame` resized by `step` increments of ×1.1 width (dividing to shrink,
/// so steps round-trip), then as `resized_to_width`.
pub fn resized_by_step(frame: Rect, step: i32, aspect: f64, visible: Rect) -> Rect {
    const FACTOR: f64 = 1.1;
    let mut width = frame.w;
    for _ in 0..step.unsigned_abs() {
        if step > 0 { width *= FACTOR } else { width /= FACTOR }
    }
    resized_to_width(frame, width, aspect, visible)
}

/// `frame` resized to `width` about its centre, height from `aspect`. Width
/// is clamped to `[MIN_WIDTH, visible.w - 2*MARGIN]`, then the frame is
/// clamped into `visible`.
pub fn resized_to_width(frame: Rect, width: f64, aspect: f64, visible: Rect) -> Rect {
    let max_width = MIN_WIDTH.max(visible.w - 2.0 * MARGIN);
    let w = width.clamp(MIN_WIDTH, max_width);
    let h = w / aspect;
    clamped(Rect::new(frame.mid_x() - w / 2.0, frame.mid_y() - h / 2.0, w, h), visible)
}

/// `frame` moved (and if needed scaled down, keeping its aspect) so it lies
/// fully inside `visible`. A frame already inside is unchanged.
pub fn clamped(frame: Rect, visible: Rect) -> Rect {
    let mut r = frame;
    if r.w > visible.w || r.h > visible.h {
        let scale = (visible.w / r.w).min(visible.h / r.h);
        let (w, h) = (r.w * scale, r.h * scale);
        r = Rect::new(r.mid_x() - w / 2.0, r.mid_y() - h / 2.0, w, h);
    }
    if r.x < visible.x { r.x = visible.x }
    if r.max_x() > visible.max_x() { r.x = visible.max_x() - r.w }
    if r.y < visible.y { r.y = visible.y }
    if r.max_y() > visible.max_y() { r.y = visible.max_y() - r.h }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIS: Rect = Rect { x: 0.0, y: 0.0, w: 1000.0, h: 800.0 };

    fn two_screens() -> Vec<ScreenInfo> {
        vec![
            ScreenInfo { frame: Rect { x: 0.0, y: 0.0, w: 1000.0, h: 800.0 }, visible: Rect { x: 0.0, y: 25.0, w: 1000.0, h: 775.0 } },
            ScreenInfo { frame: Rect { x: 1000.0, y: 0.0, w: 1200.0, h: 900.0 }, visible: Rect { x: 1000.0, y: 0.0, w: 1200.0, h: 860.0 } },
        ]
    }

    #[test]
    fn visible_frame_for_centre_on_second_screen() {
        let frame = Rect { x: 1500.0, y: 300.0, w: 400.0, h: 150.0 };
        assert_eq!(visible_frame_containing(&two_screens(), Some(frame)), two_screens()[1].visible);
    }

    #[test]
    fn visible_frame_falls_back_to_first_screen() {
        assert_eq!(visible_frame_containing(&two_screens(), None), two_screens()[0].visible);
        let off = Rect { x: 5000.0, y: 5000.0, w: 400.0, h: 150.0 };
        assert_eq!(visible_frame_containing(&two_screens(), Some(off)), two_screens()[0].visible);
    }

    #[test]
    fn visible_frame_with_no_screens_is_fallback() {
        assert_eq!(visible_frame_containing(&[], None), FALLBACK_VISIBLE);
        assert_eq!(FALLBACK_VISIBLE, Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 });
    }

    fn near(a: f64, b: f64, accuracy: f64) -> bool {
        (a - b).abs() <= accuracy
    }

    fn inside(outer: Rect, r: Rect) -> bool {
        r.x >= outer.x - 1e-9 && r.y >= outer.y - 1e-9 && r.max_x() <= outer.max_x() + 1e-9 && r.max_y() <= outer.max_y() + 1e-9
    }

    #[test]
    fn default_frame_is_60_percent_bottom_centre() {
        let f = default_frame(VIS, 3.0);
        assert!(near(f.w, 600.0, 0.5));
        assert!(near(f.mid_x(), 500.0, 0.5));
        assert!(near(f.max_y(), 800.0 - MARGIN, 0.5));
        assert!(near(f.h, 200.0, 0.5));
    }

    #[test]
    fn snap_corners() {
        let frame = Rect::new(200.0, 150.0, 400.0, 300.0);
        for target in SnapTarget::ALL {
            let s = snapped(frame, target, VIS);
            assert!(near(s.w, frame.w, 0.001) && near(s.h, frame.h, 0.001), "{target:?}");
            let top = near(s.y, VIS.y + MARGIN, 0.5);
            let bottom = near(s.max_y(), VIS.max_y() - MARGIN, 0.5);
            let left = near(s.x, VIS.x + MARGIN, 0.5);
            let right = near(s.max_x(), VIS.max_x() - MARGIN, 0.5);
            let mid_x = near(s.mid_x(), VIS.mid_x(), 0.5);
            let mid_y = near(s.mid_y(), VIS.mid_y(), 0.5);
            let ok = match target {
                SnapTarget::Top => mid_x && top,
                SnapTarget::Bottom => mid_x && bottom,
                SnapTarget::Left => mid_y && left,
                SnapTarget::Right => mid_y && right,
                SnapTarget::TopLeft => left && top,
                SnapTarget::TopRight => right && top,
                SnapTarget::BottomLeft => left && bottom,
                SnapTarget::BottomRight => right && bottom,
            };
            assert!(ok, "{target:?} → {s:?}");
        }
    }

    #[test]
    fn resize_keeps_aspect_and_centre() {
        let frame = Rect::new(300.0, 250.0, 500.0, 250.0);
        let r = resized_by_step(frame, 1, 2.0, VIS);
        assert!(near(r.w, frame.w * 1.1, 0.001));
        assert!(near(r.h, r.w / 2.0, 0.001));
        assert!(near(r.mid_x(), frame.mid_x(), 0.001));
        assert!(near(r.mid_y(), frame.mid_y(), 0.001));
    }

    #[test]
    fn resize_round_trips() {
        let frame = Rect::new(300.0, 250.0, 500.0, 250.0);
        let grown = resized_by_step(frame, 1, 2.0, VIS);
        let back = resized_by_step(grown, -1, 2.0, VIS);
        assert!(near(back.w, frame.w, 0.001));
    }

    #[test]
    fn resize_clamps_to_min_and_screen() {
        let mut frame = Rect::new(400.0, 350.0, 500.0, 250.0);
        for _ in 0..200 {
            frame = resized_by_step(frame, -1, 2.0, VIS);
        }
        assert!(near(frame.w, 360.0, 0.5));
        frame = Rect::new(400.0, 350.0, 500.0, 250.0);
        for _ in 0..200 {
            frame = resized_by_step(frame, 1, 2.0, VIS);
        }
        assert!(near(frame.w, VIS.w - 2.0 * MARGIN, 0.5));
    }

    #[test]
    fn clamp_moves_offscreen_frame_into_visible_area() {
        let f = clamped(Rect::new(2500.0, -400.0, 600.0, 200.0), VIS);
        assert!(inside(VIS, f), "{f:?}");
    }

    #[test]
    fn clamp_shrinks_oversized_frame() {
        let f = clamped(Rect::new(0.0, 0.0, 2000.0, 1600.0), VIS);
        assert!(inside(VIS, f), "{f:?}");
        assert!(near(f.w / f.h, 2000.0 / 1600.0, 0.001));
    }

    #[test]
    fn clamp_leaves_frame_already_inside_unchanged() {
        let r = Rect::new(100.0, 100.0, 400.0, 300.0);
        assert_eq!(clamped(r, VIS), r);
    }

    #[test]
    fn resized_to_width_keeps_centre_and_aspect() {
        let frame = Rect::new(300.0, 250.0, 500.0, 250.0);
        let r = resized_to_width(frame, 700.0, 2.0, VIS);
        assert!(near(r.w, 700.0, 0.001));
        assert!(near(r.h, r.w / 2.0, 0.001));
        assert!(near(r.mid_x(), frame.mid_x(), 0.001));
        assert!(near(r.mid_y(), frame.mid_y(), 0.001));
    }

    #[test]
    fn resized_to_width_clamps_to_min_and_screen() {
        let frame = Rect::new(400.0, 350.0, 500.0, 250.0);
        assert!(near(resized_to_width(frame, 10.0, 2.0, VIS).w, MIN_WIDTH, 0.5));
        assert!(near(resized_to_width(frame, 5000.0, 2.0, VIS).w, VIS.w - 2.0 * MARGIN, 0.5));
    }

    #[test]
    fn resized_to_width_stays_inside_visible() {
        let r = resized_to_width(Rect::new(950.0, 750.0, 100.0, 50.0), 900.0, 2.0, VIS);
        assert!(inside(VIS, r), "{r:?}");
    }

    #[test]
    fn works_on_a_screen_not_at_the_origin() {
        // A second monitor left of and above the main one.
        let vis = Rect::new(-1920.0, -200.0, 1920.0, 1040.0);
        let s = snapped(Rect::new(0.0, 0.0, 600.0, 200.0), SnapTarget::BottomRight, vis);
        assert!(near(s.max_x(), -MARGIN, 0.5) && near(s.max_y(), 840.0 - MARGIN, 0.5), "{s:?}");
    }
}
