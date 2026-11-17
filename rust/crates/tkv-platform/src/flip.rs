//! Converting between AppKit's coordinates (origin bottom-left of the main
//! screen, y up) and the app's (origin top-left, y down).

use tkv_core::Rect;

/// Flips `rect` between y-up and y-down about the main screen, whose
/// height is `primary_height`. The same formula works both ways.
pub fn flip_y(rect: Rect, primary_height: f64) -> Rect {
    Rect::new(rect.x, primary_height - (rect.y + rect.h), rect.w, rect.h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flip_y_known_value() {
        let up = Rect::new(10.0, 100.0, 200.0, 50.0);
        assert_eq!(flip_y(up, 900.0), Rect::new(10.0, 750.0, 200.0, 50.0));
    }

    #[test]
    fn flip_y_round_trips() {
        let r = Rect::new(-300.0, 1234.5, 640.0, 220.0);
        assert_eq!(flip_y(flip_y(r, 1117.0), 1117.0), r);
    }
}
