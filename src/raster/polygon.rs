//! Scanline polygon filling in fixed point, aliased or anti-aliased.
//!
//! Vertices are in 28.4 fixed point screen coordinates. The aliased fill
//! samples pixel centers. The anti-aliased fill samples [`SUBROWS`] rows per
//! pixel and measures exact horizontal coverage from the fixed point
//! crossings, accumulating it in a one-row buffer (ADR 0013).
use crate::color::DisplayColor;
use crate::primitive::Polygon;
use crate::raster::Surface;

use alloc::vec::Vec;
use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;

/// Sub-pixel precision of polygon vertices: 4 bits.
pub(crate) const SHIFT: i32 = 4;
/// One pixel in fixed point.
pub(crate) const ONE: i32 = 1 << SHIFT;
const HALF: i32 = ONE / 2;

/// Sample rows per pixel row when anti-aliasing.
const SUBROWS: i32 = 4;
/// Coverage of a fully covered pixel: `SUBROWS` rows of `ONE` units.
const FULL: i32 = SUBROWS * ONE;

/// Fills a [`Polygon`] clipped to `clip`.
pub(crate) fn draw<C: DisplayColor>(
    polygon: &Polygon<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    surface.set_state(clip, polygon.paint.alpha);

    let clip = surface.clip();

    if clip.size.width == 0 || clip.size.height == 0 {
        return;
    }

    if polygon.antialias {
        draw_antialiased(polygon, &clip, surface);
    } else {
        draw_aliased(polygon, &clip, surface);
    }
}

fn draw_aliased<C: DisplayColor>(
    polygon: &Polygon<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let y0 = clip.top_left.y;
    let y1 = y0 + clip.size.height as i32;
    let mut crossings = Vec::new();

    for y in y0..y1 {
        spans(polygon, y * ONE + HALF, &mut crossings, |x, next| {
            // Pixels whose centers lie in `[x, next)`.
            let start = (x - HALF + ONE - 1).div_euclid(ONE);
            let end = (next - HALF + ONE - 1).div_euclid(ONE);

            surface.hspan(y, start, end, polygon.paint.color);
        });
    }
}

fn draw_antialiased<C: DisplayColor>(
    polygon: &Polygon<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let y0 = clip.top_left.y;
    let y1 = y0 + clip.size.height as i32;
    let left = clip.top_left.x * ONE;
    let right = left + clip.size.width as i32 * ONE;
    let width = clip.size.width as usize;
    let color = polygon.paint.color;

    let mut crossings = Vec::new();
    // `partial[i]`: coverage of the pixels at the ends of spans.
    // `full[i]`: difference array counting fully covered sub-rows.
    let mut accumulator = surface.take_scratch();
    accumulator.clear();
    accumulator.resize(2 * (width + 1), 0);
    let (partial, full) = accumulator.split_at_mut(width + 1);

    for y in y0..y1 {
        let mut min = usize::MAX;
        let mut max = 0;

        for subrow in 0..SUBROWS {
            let sample = y * ONE + (2 * subrow + 1) * ONE / (2 * SUBROWS);

            spans(polygon, sample, &mut crossings, |a, b| {
                let a = a.clamp(left, right) - left;
                let b = b.clamp(left, right) - left;

                if a >= b {
                    return;
                }

                let first = (a >> SHIFT) as usize;
                let last = ((b - 1) >> SHIFT) as usize;

                if first == last {
                    partial[first] += b - a;
                } else {
                    partial[first] += ONE - (a & (ONE - 1));
                    partial[last] += b - (last as i32) * ONE;

                    if last > first + 1 {
                        full[first + 1] += 1;
                        full[last] -= 1;
                    }
                }

                min = min.min(first);
                max = max.max(last);
            });
        }

        if min > max {
            continue;
        }

        let x0 = clip.top_left.x;
        let mut run_start = None;
        let mut covered = 0;

        for i in min..=max {
            covered += full[i];
            let coverage = (partial[i] + covered * ONE).min(FULL);
            partial[i] = 0;
            full[i] = 0;

            if coverage == FULL {
                let _ = run_start.get_or_insert(i);
                continue;
            }

            if let Some(start) = run_start.take() {
                surface.hspan(y, x0 + start as i32, x0 + i as i32, color);
            }

            if coverage > 0 {
                let alpha = ((coverage * 255 + FULL / 2) / FULL) as u8;
                surface.blend_pixel(x0 + i as i32, y, color, alpha);
            }
        }

        if let Some(start) = run_start {
            surface.hspan(y, x0 + start as i32, x0 + max as i32 + 1, color);
        }

        full[max + 1] = 0;
    }

    surface.put_scratch(accumulator);
}

/// Calls `f` with every span `[x0, x1)` (fixed point) inside the polygon on
/// the horizontal line `sample` (fixed point), according to its fill rule.
fn spans(
    polygon: &Polygon<impl Sized>,
    sample: i32,
    crossings: &mut Vec<(i32, i32)>,
    mut f: impl FnMut(i32, i32),
) {
    crossings.clear();

    for_each_edge(polygon, |a, b| {
        let (top, bottom, winding) = if a.y < b.y {
            (a, b, 1)
        } else if a.y > b.y {
            (b, a, -1)
        } else {
            return;
        };

        if sample < top.y || sample >= bottom.y {
            return;
        }

        let dy = i64::from(bottom.y - top.y);
        let t = i64::from(sample - top.y);
        let x = i64::from(top.x) + t * i64::from(bottom.x - top.x) / dy;

        crossings.push((x as i32, winding));
    });

    crossings.sort_unstable_by_key(|(x, _)| *x);

    let mut winding = 0;

    for pair in crossings.windows(2) {
        let (x, w) = pair[0];
        let (next, _) = pair[1];

        winding += w;

        let inside = if polygon.even_odd {
            winding % 2 != 0
        } else {
            winding != 0
        };

        if inside && next > x {
            f(x, next);
        }
    }
}

/// Calls `f` for every edge of every (implicitly closed) contour.
fn for_each_edge<C>(polygon: &Polygon<C>, mut f: impl FnMut(Point, Point)) {
    let mut start = 0;

    for &end in polygon.ends.iter() {
        let contour = &polygon.points[start..end as usize];

        if contour.len() >= 2 {
            for pair in contour.windows(2) {
                f(pair[0], pair[1]);
            }

            f(contour[contour.len() - 1], contour[0]);
        }

        start = end as usize;
    }
}

/// The pixel bounding box of fixed point points.
pub(crate) fn bounds(points: &[Point]) -> Option<Rectangle> {
    let first = points.first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);

    for p in points {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }

    let x0 = x0.div_euclid(ONE);
    let y0 = y0.div_euclid(ONE);
    let x1 = x1.div_euclid(ONE) + 1;
    let y1 = y1.div_euclid(ONE) + 1;

    Some(Rectangle::new(
        Point::new(x0, y0),
        Size::new((x1 - x0) as u32, (y1 - y0) as u32),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Paint;
    use embedded_graphics::pixelcolor::{Rgb888, RgbColor};

    fn polygon(
        points: &[(i32, i32)],
        ends: &[u32],
        even_odd: bool,
        antialias: bool,
    ) -> Polygon<Rgb888> {
        Polygon {
            points: points.iter().map(|&(x, y)| Point::new(x, y)).collect(),
            ends: ends.into(),
            even_odd,
            antialias,
            paint: Paint {
                color: Rgb888::WHITE,
                alpha: 255,
            },
            layer_clip: Rectangle::zero(),
        }
    }

    /// Renders into a 6x6 black surface and returns the red channel.
    fn render(polygon: &Polygon<Rgb888>, rows: u32) -> [[u8; 6]; 6] {
        let mut out = [[0; 6]; 6];

        for top in (0..6).step_by(rows as usize) {
            let area = Rectangle::new(
                Point::new(0, top),
                Size::new(6, rows.min(6 - top as u32)),
            );
            let mut buffer = [Rgb888::BLACK; 36];
            let mut surface = Surface::new(&mut buffer, area);
            draw(polygon, &area, &mut surface);

            for (i, p) in surface.pixels().iter().enumerate() {
                out[top as usize + i / 6][i % 6] = p.r();
            }
        }

        out
    }

    fn px(points: &[(i32, i32)]) -> alloc::vec::Vec<(i32, i32)> {
        points.iter().map(|&(x, y)| (x * ONE, y * ONE)).collect()
    }

    #[test]
    fn fills_a_square() {
        for antialias in [false, true] {
            let square = px(&[(1, 1), (4, 1), (4, 4), (1, 4)]);
            let out = render(&polygon(&square, &[4], false, antialias), 6);

            assert_eq!(out[0], [0; 6]);
            assert_eq!(out[1], [0, 255, 255, 255, 0, 0]);
            assert_eq!(out[3], [0, 255, 255, 255, 0, 0]);
            assert_eq!(out[4], [0; 6]);
        }
    }

    #[test]
    fn fill_rules() {
        let squares = px(&[
            (0, 0),
            (6, 0),
            (6, 6),
            (0, 6),
            (2, 2),
            (4, 2),
            (4, 4),
            (2, 4),
        ]);

        for antialias in [false, true] {
            let nonzero =
                render(&polygon(&squares, &[4, 8], false, antialias), 6);
            assert_eq!(nonzero[3], [255; 6]);

            let even_odd =
                render(&polygon(&squares, &[4, 8], true, antialias), 6);
            assert_eq!(even_odd[3], [255, 255, 0, 0, 255, 255]);
        }
    }

    #[test]
    fn half_covered_pixels_are_half_blended() {
        // From x = 1.5 to 4.5, full rows 1..3.
        let rect = [(24, 16), (72, 16), (72, 48), (24, 48)];
        let out = render(&polygon(&rect, &[4], false, true), 6);

        assert_eq!(out[1], [0, 128, 255, 255, 128, 0]);
    }

    #[test]
    fn diagonal_edges_are_smooth_and_strip_independent() {
        let triangle = px(&[(0, 0), (6, 0), (0, 6)]);
        let p = polygon(&triangle, &[3], false, true);
        let full = render(&p, 6);

        // The pixels crossed by the diagonal are half covered.
        for i in 0..6 {
            assert!((100..=156).contains(&full[i][5 - i]), "{full:?}");
        }

        for rows in 1..6 {
            assert_eq!(render(&p, rows), full, "{rows} rows per strip");
        }
    }
}
