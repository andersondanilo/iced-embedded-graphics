//! Conversions from iced's `f32` geometry to integer pixel geometry.
//!
//! Everything is rounded once, when a primitive is recorded, so the raster
//! code never touches floats (ADR 0005).
use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;

/// Coordinates are clamped to this range so integer math cannot overflow.
const LIMIT: f32 = 1_048_576.0;

/// Rounds a logical coordinate to the nearest pixel.
pub(crate) fn coord(value: f32) -> i32 {
    // `NaN` turns into 0 with `as`.
    libm::roundf(value.clamp(-LIMIT, LIMIT)) as i32
}

/// Rounds a length to whole pixels (at least 0).
pub(crate) fn length(value: f32) -> u32 {
    coord(value).max(0) as u32
}

/// Converts an iced rectangle to a pixel rectangle by rounding its edges.
pub(crate) fn rectangle(r: iced_core::Rectangle) -> Rectangle {
    let x0 = coord(r.x);
    let y0 = coord(r.y);
    let x1 = coord(r.x + r.width);
    let y1 = coord(r.y + r.height);

    Rectangle::new(
        Point::new(x0, y0),
        Size::new((x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32),
    )
}

/// Returns the intersection of two rectangles, or a zero sized one.
pub(crate) fn intersect(a: &Rectangle, b: &Rectangle) -> Rectangle {
    let r = a.intersection(b);

    if r.size.width == 0 || r.size.height == 0 {
        Rectangle::zero()
    } else {
        r
    }
}

/// Returns `true` if the rectangle covers no pixels.
pub(crate) fn is_empty(r: &Rectangle) -> bool {
    r.size.width == 0 || r.size.height == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles_round_their_edges() {
        let r = rectangle(iced_core::Rectangle::new(
            iced_core::Point::new(0.4, 0.6),
            iced_core::Size::new(10.2, 9.8),
        ));

        assert_eq!(r, Rectangle::new(Point::new(0, 1), Size::new(11, 9)));
    }

    #[test]
    fn infinite_rectangles_are_clamped() {
        let r = rectangle(iced_core::Rectangle::new(
            iced_core::Point::ORIGIN,
            iced_core::Size::INFINITE,
        ));

        assert!(r.size.width > 1_000_000);
    }
}
