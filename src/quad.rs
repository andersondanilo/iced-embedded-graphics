//! Quads: rectangles with a background and a border.
use crate::color::DisplayColor;
use crate::primitive::Quad;
use crate::raster::Surface;

use embedded_graphics::geometry::Point;
use embedded_graphics::primitives::Rectangle;

/// Draws a [`Quad`] clipped to `clip`.
pub(crate) fn draw<C: DisplayColor>(
    quad: &Quad<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let rect = quad.rect;

    if let Some(fill) = quad.fill {
        surface.set_state(clip, fill.alpha);
        fill_rect(surface, &rect, fill.color);
    }

    if let Some((width, paint)) = quad.border {
        surface.set_state(clip, paint.alpha);

        let w = rect.size.width;
        let h = rect.size.height;
        let width = width.min(w / 2).min(h / 2).max(1);
        let tl = rect.top_left;

        // Four non-overlapping bands, so translucent borders blend once.
        let bands = [
            Rectangle::new(tl, (w, width).into()),
            Rectangle::new(
                tl + Point::new(0, (h - width) as i32),
                (w, width).into(),
            ),
            Rectangle::new(
                tl + Point::new(0, width as i32),
                (width, h.saturating_sub(2 * width)).into(),
            ),
            Rectangle::new(
                tl + Point::new((w - width) as i32, width as i32),
                (width, h.saturating_sub(2 * width)).into(),
            ),
        ];

        for band in &bands {
            fill_rect(surface, band, paint.color);
        }
    }
}

fn fill_rect<C: DisplayColor>(
    surface: &mut Surface<'_, C>,
    rect: &Rectangle,
    color: C,
) {
    let x0 = rect.top_left.x;
    let x1 = x0 + rect.size.width as i32;

    for y in rect.rows() {
        surface.hspan(y, x0, x1, color);
    }
}
