//! Scanline polygon filling in fixed point.
use crate::color::DisplayColor;
use crate::primitive::Polygon;
use crate::raster::Surface;

use alloc::vec::Vec;
use embedded_graphics::geometry::Point;
use embedded_graphics::primitives::Rectangle;

/// Sub-pixel precision of polygon vertices: 4 bits.
pub(crate) const SHIFT: i32 = 4;
/// One pixel in fixed point.
pub(crate) const ONE: i32 = 1 << SHIFT;
const HALF: i32 = ONE / 2;

/// Fills a [`Polygon`] clipped to `clip`, sampling pixel centers (no
/// anti-aliasing).
pub(crate) fn draw<C: DisplayColor>(
    polygon: &Polygon<C>,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    surface.set_state(clip, polygon.paint.alpha);

    let y0 = clip.top_left.y;
    let y1 = y0 + clip.size.height as i32;
    let mut crossings: Vec<(i32, i32)> = Vec::new();

    for y in y0..y1 {
        let sample = y * ONE + HALF;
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
                // Pixels whose centers lie in `[x, next)`.
                let start = (x - HALF + ONE - 1).div_euclid(ONE);
                let end = (next - HALF + ONE - 1).div_euclid(ONE);

                surface.hspan(y, start, end, polygon.paint.color);
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Paint;
    use embedded_graphics::geometry::Size;
    use embedded_graphics::pixelcolor::{Rgb888, RgbColor};

    fn render(
        points: &[(i32, i32)],
        ends: &[u32],
        even_odd: bool,
    ) -> [[u8; 6]; 6] {
        let polygon = Polygon {
            points: points
                .iter()
                .map(|&(x, y)| Point::new(x * ONE, y * ONE))
                .collect(),
            ends: ends.into(),
            even_odd,
            paint: Paint {
                color: Rgb888::WHITE,
                alpha: 255,
            },
        };

        let area = Rectangle::new(Point::zero(), Size::new(6, 6));
        let mut buffer = [Rgb888::BLACK; 36];
        let mut surface = Surface::new(&mut buffer, area);
        draw(&polygon, &area, &mut surface);

        let mut out = [[0; 6]; 6];
        for (i, p) in surface.pixels().iter().enumerate() {
            out[i / 6][i % 6] = u8::from(*p == Rgb888::WHITE);
        }
        out
    }

    #[test]
    fn fills_a_square() {
        let out = render(&[(1, 1), (4, 1), (4, 4), (1, 4)], &[4], false);

        assert_eq!(out[0], [0; 6]);
        assert_eq!(out[1], [0, 1, 1, 1, 0, 0]);
        assert_eq!(out[3], [0, 1, 1, 1, 0, 0]);
        assert_eq!(out[4], [0; 6]);
    }

    #[test]
    fn fill_rules() {
        let squares = [
            (0, 0),
            (6, 0),
            (6, 6),
            (0, 6),
            (2, 2),
            (4, 2),
            (4, 4),
            (2, 4),
        ];

        let nonzero = render(&squares, &[4, 8], false);
        assert_eq!(nonzero[3], [1; 6]);

        let even_odd = render(&squares, &[4, 8], true);
        assert_eq!(even_odd[3], [1, 1, 0, 0, 1, 1]);
    }
}
