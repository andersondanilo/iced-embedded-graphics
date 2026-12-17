//! Quads: rectangles with rounded corners, a background and a border.
//!
//! Quads are rasterized row by row with integer math: each row is a
//! horizontal span of the outer shape, minus the span of the inner shape
//! (the rectangle shrunk by the border width) for the border.
use crate::color::DisplayColor;
use crate::convert::is_empty;
use crate::primitive::Quad;
use crate::raster::Surface;

use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;

/// Draws a [`Quad`] clipped to `clip`.
pub(crate) fn draw<C: DisplayColor>(
    quad: &Quad<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    // Only the rows and columns of the clip that are in the surface.
    surface.set_state(clip, 255);
    let clip = &surface.clip();

    if is_empty(clip) {
        return;
    }

    if quad.antialias && quad.radii.iter().any(|&r| r > 0) {
        draw_antialiased(quad, clip, surface);
    } else {
        draw_aliased(quad, clip, surface);
    }
}

/// Samples per pixel axis when computing corner coverage.
const SAMPLES: i32 = 4;
/// Sub-pixel units per pixel (samples sit at the center of each cell).
const UNITS: i32 = 2 * SAMPLES;

/// Draws a rounded [`Quad`] with anti-aliased corners.
///
/// Only the columns covered by a corner in a given row are sampled
/// (`SAMPLES`²) per pixel; the rest of the row is a plain span, exactly like
/// the aliased path.
fn draw_antialiased<C: DisplayColor>(
    quad: &Quad<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let r = quad.rect;
    let outer = Shape::new(r, quad.radii);
    let top = r.top_left.y;
    let bottom = top + r.size.height as i32;
    let x0 = r.top_left.x;
    let x1 = x0 + r.size.width as i32;
    let y0 = top.max(clip.top_left.y);
    let y1 = bottom.min(clip.top_left.y + clip.size.height as i32);

    let border = quad.border.and_then(|(width, paint)| {
        let width = width.min(r.size.width / 2).min(r.size.height / 2);

        (width > 0).then(|| {
            let inner = Shape::new(
                Rectangle::new(
                    r.top_left + Point::new(width as i32, width as i32),
                    Size::new(
                        r.size.width - 2 * width,
                        r.size.height - 2 * width,
                    ),
                ),
                quad.radii.map(|radius| radius.saturating_sub(width)),
            );

            (width as i32, inner, paint)
        })
    });

    // The corner columns that are visible.
    let clip_left = clip.top_left.x;
    let clip_right = clip_left + clip.size.width as i32;

    for y in y0..y1 {
        let row = outer.row(y);
        let middle = (x0 + row.left as i32, x1 - row.right as i32);
        let edges = (x0.max(clip_left)..middle.0.min(clip_right))
            .chain(middle.1.max(clip_left)..x1.min(clip_right));

        if let Some(fill) = quad.fill {
            surface.set_state(clip, fill.alpha);
            surface.hspan(y, middle.0, middle.1, fill.color);

            for x in edges.clone() {
                let coverage = row.coverage(x);

                if coverage > 0 {
                    surface.blend_pixel(x, y, fill.color, alpha(coverage));
                }
            }
        } else if let Some(ramp) = &quad.gradient {
            surface.set_state(clip, 255);
            ramp.span(surface, y, middle.0, middle.1);

            for x in edges.clone() {
                let coverage = row.coverage(x);

                if coverage > 0 {
                    ramp.blend_pixel(surface, x, y, alpha(coverage));
                }
            }
        }

        if let Some((width, inner, paint)) = &border {
            surface.set_state(clip, paint.alpha);

            if y < top + width || y >= bottom - width {
                surface.hspan(y, middle.0, middle.1, paint.color);
            } else {
                surface.hspan(
                    y,
                    middle.0,
                    (x0 + width).min(middle.1),
                    paint.color,
                );
                surface.hspan(
                    y,
                    (x1 - width).max(middle.0),
                    middle.1,
                    paint.color,
                );
            }

            let inner = inner.row(y);

            for x in edges {
                let coverage =
                    row.coverage(x).saturating_sub(inner.coverage(x));

                if coverage > 0 {
                    surface.blend_pixel(x, y, paint.color, alpha(coverage));
                }
            }
        }
    }
}

/// Converts a sample count (`0..=SAMPLES²`) to an alpha.
fn alpha(coverage: u32) -> u8 {
    let full = (SAMPLES * SAMPLES) as u32;

    ((coverage * 255 + full / 2) / full) as u8
}

fn draw_aliased<C: DisplayColor>(
    quad: &Quad<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let outer = Shape::new(quad.rect, quad.radii);
    let top = quad.rect.top_left.y;
    let bottom = top + quad.rect.size.height as i32;
    let y0 = top.max(clip.top_left.y);
    let y1 = bottom.min(clip.top_left.y + clip.size.height as i32);

    if let Some(fill) = quad.fill {
        surface.set_state(clip, fill.alpha);

        for y in y0..y1 {
            let (x0, x1) = outer.span(y);
            surface.hspan(y, x0, x1, fill.color);
        }
    } else if let Some(ramp) = &quad.gradient {
        surface.set_state(clip, 255);

        for y in y0..y1 {
            let (x0, x1) = outer.span(y);
            ramp.span(surface, y, x0, x1);
        }
    }

    if let Some((width, paint)) = quad.border {
        let r = quad.rect;
        let width = width.min(r.size.width / 2).min(r.size.height / 2);

        if width == 0 {
            return;
        }

        let inner = Shape::new(
            Rectangle::new(
                r.top_left
                    + embedded_graphics::geometry::Point::new(
                        width as i32,
                        width as i32,
                    ),
                embedded_graphics::geometry::Size::new(
                    r.size.width - 2 * width,
                    r.size.height - 2 * width,
                ),
            ),
            quad.radii.map(|radius| radius.saturating_sub(width)),
        );
        let inner_top = top + width as i32;
        let inner_bottom = bottom - width as i32;

        surface.set_state(clip, paint.alpha);

        for y in y0..y1 {
            let (x0, x1) = outer.span(y);

            if y >= inner_top && y < inner_bottom {
                let (i0, i1) = inner.span(y);

                surface.hspan(y, x0, i0.max(x0), paint.color);
                surface.hspan(y, i1.min(x1), x1, paint.color);
            } else {
                surface.hspan(y, x0, x1, paint.color);
            }
        }
    }
}

/// A rectangle with (possibly) rounded corners.
struct Shape {
    rect: Rectangle,
    /// Top left, top right, bottom right, bottom left.
    radii: [u32; 4],
}

impl Shape {
    fn new(rect: Rectangle, radii: [u32; 4]) -> Self {
        let max = rect.size.width.min(rect.size.height) / 2;

        Self {
            rect,
            radii: radii.map(|r| r.min(max)),
        }
    }

    /// Prepares the coverage of the pixels of row `y`.
    fn row(&self, y: i32) -> Row {
        let top = self.rect.top_left.y;
        let bottom = top + self.rect.size.height as i32;
        let x0 = self.rect.top_left.x;
        let x1 = x0 + self.rect.size.width as i32;

        if y < top || y >= bottom {
            return Row {
                x0,
                x1: x0,
                left: 0,
                right: 0,
                left_extents: [0; SAMPLES as usize],
                right_extents: [0; SAMPLES as usize],
            };
        }

        let [tl, tr, br, bl] = self.radii;
        let from_top = (y - top) as u32;
        let from_bottom = (bottom - 1 - y) as u32;
        // The corners of a side never share a row: radii are at most half
        // of the height.
        let pick = |top: u32, bottom: u32| {
            if from_top < top {
                (top, from_top)
            } else if from_bottom < bottom {
                (bottom, from_bottom)
            } else {
                (0, 0)
            }
        };
        let (left, left_row) = pick(tl, bl);
        let (right, right_row) = pick(tr, br);

        Row {
            x0,
            x1,
            left,
            right,
            left_extents: extents(left, left_row),
            right_extents: extents(right, right_row),
        }
    }

    /// Returns the horizontal span `[x0, x1)` covered by the shape at row `y`.
    fn span(&self, y: i32) -> (i32, i32) {
        let top = self.rect.top_left.y;
        let bottom = top + self.rect.size.height as i32;
        let [tl, tr, br, bl] = self.radii;

        let from_top = (y - top) as u32;
        let from_bottom = (bottom - 1 - y) as u32;

        let left = inset(tl, from_top).max(inset(bl, from_bottom));
        let right = inset(tr, from_top).max(inset(br, from_bottom));

        let x0 = self.rect.top_left.x;
        let x1 = x0 + self.rect.size.width as i32;

        (x0 + left as i32, x1 - right as i32)
    }
}

/// A row of a [`Shape`], ready to tell the coverage of its pixels.
///
/// A pixel has `SAMPLES`² samples, at the centers of a grid of cells of 2
/// sub-pixel units ([`UNITS`] per pixel). In a corner, a sample is inside
/// when it is within the radius of the corner's center; the samples of a
/// sample row that are inside are the ones up to a horizontal extent from
/// the center, computed once per row (a square root) instead of testing
/// every sample of every pixel.
struct Row {
    /// The columns `[x0, x1)` of the shape in this row (empty outside it).
    x0: i32,
    x1: i32,
    /// The radii of the corners that cover the row (0: none).
    left: u32,
    right: u32,
    /// Per sample row, how far from the corner's center (in sub-pixel
    /// units) samples are inside.
    left_extents: [u32; SAMPLES as usize],
    right_extents: [u32; SAMPLES as usize],
}

impl Row {
    /// How many of the `SAMPLES`² samples of the pixel at column `x` are
    /// inside the shape.
    fn coverage(&self, x: i32) -> u32 {
        if x < self.x0 || x >= self.x1 {
            return 0;
        }

        let from_left = (x - self.x0) as u32;
        let from_right = (self.x1 - 1 - x) as u32;

        if from_left < self.left {
            corner_coverage(self.left, from_left, &self.left_extents)
        } else if from_right < self.right {
            corner_coverage(self.right, from_right, &self.right_extents)
        } else {
            (SAMPLES * SAMPLES) as u32
        }
    }
}

/// For the pixel row that is `row` pixels away from the edge of a corner of
/// the given `radius` (`row < radius`): per sample row, the largest
/// horizontal distance from the corner's center (in sub-pixel units) that
/// is still within the radius.
fn extents(radius: u32, row: u32) -> [u32; SAMPLES as usize] {
    let mut extents = [0; SAMPLES as usize];

    if row >= radius {
        return extents;
    }

    let units = UNITS as u64;
    let r = u64::from(radius) * units;

    for (j, extent) in extents.iter_mut().enumerate() {
        // The distance of the sample row from the center: at least 1.
        let dy = r - (u64::from(row) * units + 2 * j as u64 + 1);
        let n = r * r - dy * dy;

        *extent = match u32::try_from(n) {
            Ok(n) => isqrt(n),
            Err(_) => isqrt_u64(n) as u32,
        };
    }

    extents
}

/// How many samples of the pixel that is `column` pixels away from the side
/// of a corner of the given `radius` (`column < radius`) are inside it.
fn corner_coverage(
    radius: u32,
    column: u32,
    extents: &[u32; SAMPLES as usize],
) -> u32 {
    let units = UNITS as i64;
    // The distance from the center of the first sample of the pixel; the
    // next ones are 2 units closer each.
    let first = i64::from(radius) * units - i64::from(column) * units - 1;
    let mut count = 0;

    for &extent in extents {
        // Samples `i` with `first - 2 * i <= extent` are inside.
        let outside = (first - i64::from(extent) + 1).div_euclid(2);

        count +=
            (i64::from(SAMPLES) - outside.clamp(0, i64::from(SAMPLES))) as u32;
    }

    count
}

/// How many pixels a corner of the given `radius` cuts from the row that is
/// `row` pixels away from the edge.
///
/// The row is sampled at its center: the corner circle is centered at
/// `radius` and the row center is at `row + 0.5`. Everything is doubled to
/// stay in integers.
fn inset(radius: u32, row: u32) -> u32 {
    if row >= radius {
        return 0;
    }

    let r2 = 2 * radius;
    let dy2 = r2 - 2 * row - 1;
    let extent2 = isqrt(r2 * r2 - dy2 * dy2);

    radius - extent2.div_ceil(2)
}

/// Integer square root (floor).
fn isqrt(n: u32) -> u32 {
    if n < 2 {
        return n;
    }

    let mut x = n;
    let mut y = x.div_ceil(2);

    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }

    x
}

/// Integer square root (floor) of a `u64`, for huge radii.
fn isqrt_u64(n: u64) -> u64 {
    if n < 2 {
        return n;
    }

    let mut x = n;
    let mut y = x.div_ceil(2);

    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }

    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isqrt_floors() {
        for n in 0..2000 {
            let r = isqrt(n);
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "{n}");
        }
    }

    /// Whether a point in sub-pixel units is inside the shape, tested
    /// directly: what [`Row::coverage`] must count.
    fn contains(shape: &Shape, sx: i32, sy: i32) -> bool {
        let x0 = shape.rect.top_left.x * UNITS;
        let y0 = shape.rect.top_left.y * UNITS;
        let x1 = x0 + shape.rect.size.width as i32 * UNITS;
        let y1 = y0 + shape.rect.size.height as i32 * UNITS;

        if sx < x0 || sy < y0 || sx >= x1 || sy >= y1 {
            return false;
        }

        let [tl, tr, br, bl] = shape.radii.map(|r| r as i32 * UNITS);

        let (cx, cy, r) = if sx < x0 + tl && sy < y0 + tl {
            (x0 + tl, y0 + tl, tl)
        } else if sx >= x1 - tr && sy < y0 + tr {
            (x1 - tr, y0 + tr, tr)
        } else if sx >= x1 - br && sy >= y1 - br {
            (x1 - br, y1 - br, br)
        } else if sx < x0 + bl && sy >= y1 - bl {
            (x0 + bl, y1 - bl, bl)
        } else {
            return true;
        };

        let (dx, dy) = (i64::from(sx - cx), i64::from(sy - cy));

        dx * dx + dy * dy <= i64::from(r) * i64::from(r)
    }

    #[test]
    fn row_coverage_counts_the_samples_inside() {
        let shapes = [
            (Size::new(12, 12), [5; 4]),
            (Size::new(20, 9), [0, 1, 2, 4]),
            (Size::new(7, 30), [3, 3, 0, 9]),
            (Size::new(40, 40), [20; 4]),
            (Size::new(1, 1), [4; 4]),
            (Size::new(0, 5), [2; 4]),
        ];

        for (size, radii) in shapes {
            let shape =
                Shape::new(Rectangle::new(Point::new(3, -2), size), radii);

            for y in -4..42 {
                let row = shape.row(y);

                for x in 0..46 {
                    let mut expected = 0;

                    for j in 0..SAMPLES {
                        for i in 0..SAMPLES {
                            expected += u32::from(contains(
                                &shape,
                                x * UNITS + 2 * i + 1,
                                y * UNITS + 2 * j + 1,
                            ));
                        }
                    }

                    assert_eq!(
                        row.coverage(x),
                        expected,
                        "{size:?} {radii:?} at {x},{y}"
                    );
                }
            }
        }
    }

    #[test]
    fn huge_radii_use_the_wide_square_root() {
        let [extent, ..] = extents(100_000, 99_999);

        assert_eq!(extent, 100_000 * UNITS as u32 - 1);
        assert_eq!(isqrt_u64(u64::from(u32::MAX) + 1), 1 << 16);
    }

    #[test]
    fn rounded_spans_are_symmetric() {
        let shape = Shape::new(
            Rectangle::new(Point::new(0, 0), Size::new(10, 10)),
            [4; 4],
        );

        let spans: alloc::vec::Vec<_> =
            (0..10).map(|y| shape.span(y)).collect();

        assert_eq!(spans[0], (2, 8));
        assert_eq!(spans[1], (1, 9));
        assert_eq!(spans[4], (0, 10));
        for y in 0..10 {
            assert_eq!(spans[y], spans[9 - y]);
            assert_eq!(spans[y].0, 10 - spans[y].1);
        }
    }

    #[test]
    fn square_corners_cover_everything() {
        let shape = Shape::new(
            Rectangle::new(Point::new(2, 3), Size::new(4, 2)),
            [0; 4],
        );

        assert_eq!(shape.span(3), (2, 6));
        assert_eq!(shape.span(4), (2, 6));
    }
}
