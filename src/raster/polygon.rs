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
/// The distance between sample rows when anti-aliasing.
const STEP: i32 = ONE / SUBROWS;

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
    let mut scanner =
        Scanner::new(polygon, y0 * ONE + HALF, y1 * ONE, ONE, surface);

    for y in y0..y1 {
        scanner.spans(|x, next| {
            // Pixels whose centers lie in `[x, next)`.
            let start = (x - HALF + ONE - 1).div_euclid(ONE);
            let end = (next - HALF + ONE - 1).div_euclid(ONE);

            surface.hspan(y, start, end, polygon.paint.color);
        });
    }

    scanner.finish(surface);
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

    let mut scanner =
        Scanner::new(polygon, y0 * ONE + STEP / 2, y1 * ONE, STEP, surface);
    // `partial[i]`: coverage of the pixels at the ends of spans.
    // `full[i]`: difference array counting fully covered sub-rows.
    // `touched`: a bit per column where `partial` or `full` is not zero.
    // Between touched columns the coverage is constant, so the row is
    // drawn without visiting every pixel (the inside of a ring, a long
    // solid run).
    let words = (width + 1).div_ceil(32);
    let mut accumulator = surface.take_scratch();
    accumulator.clear();
    accumulator.resize(2 * (width + 1) + words, 0);
    let (partial, rest) = accumulator.split_at_mut(width + 1);
    let (full, touched) = rest.split_at_mut(width + 1);
    let x0 = clip.top_left.x;

    for y in y0..y1 {
        let mut min = usize::MAX;
        let mut max = 0;

        // The sample rows are at `y * ONE + STEP / 2 + subrow * STEP`.
        for _ in 0..SUBROWS {
            scanner.spans(|a, b| {
                let a = a.clamp(left, right) - left;
                let b = b.clamp(left, right) - left;

                if a >= b {
                    return;
                }

                let first = (a >> SHIFT) as usize;
                let last = ((b - 1) >> SHIFT) as usize;
                let mut touch =
                    |i: usize| touched[i / 32] |= (1_u32 << (i % 32)) as i32;

                if first == last {
                    partial[first] += b - a;
                } else {
                    partial[first] += ONE - (a & (ONE - 1));
                    partial[last] += b - (last as i32) * ONE;

                    if last > first + 1 {
                        full[first + 1] += 1;
                        full[last] -= 1;
                        touch(first + 1);
                    }
                }

                touch(first);
                touch(last);
                min = min.min(first);
                max = max.max(last);
            });
        }

        if min > max {
            continue;
        }

        // The start of the run of fully covered pixels being gathered.
        let mut run_start: Option<usize> = None;
        // Draws the columns `[from, to)`, which share a coverage.
        let mut emit = |run_start: &mut Option<usize>,
                        from: usize,
                        to: usize,
                        coverage: i32| {
            if coverage == FULL {
                let _ = run_start.get_or_insert(from);
                return;
            }

            if let Some(start) = run_start.take() {
                surface.hspan(y, x0 + start as i32, x0 + from as i32, color);
            }

            if coverage > 0 {
                let alpha = ((coverage * 255 + FULL / 2) / FULL) as u8;

                for i in from..to {
                    surface.blend_pixel(x0 + i as i32, y, color, alpha);
                }
            }
        };

        let mut covered = 0;
        // The next column to draw.
        let mut next = min;

        let words = touched.iter_mut().enumerate();

        for (word, bits) in words.take(max / 32 + 1).skip(min / 32) {
            let mut bits = core::mem::take(bits) as u32;

            while bits != 0 {
                let i = word * 32 + bits.trailing_zeros() as usize;
                bits &= bits - 1;

                if i > next {
                    emit(&mut run_start, next, i, (covered * ONE).min(FULL));
                }

                covered += full[i];
                let coverage = (partial[i] + covered * ONE).min(FULL);
                partial[i] = 0;
                full[i] = 0;

                emit(&mut run_start, i, i + 1, coverage);
                next = i + 1;
            }
        }

        if let Some(start) = run_start {
            surface.hspan(y, x0 + start as i32, x0 + next as i32, color);
        }
    }

    surface.put_scratch(accumulator);
    scanner.finish(surface);
}

/// An edge of a polygon crossing the sample rows being scanned.
///
/// Its crossing with the sample row `top + t` is
/// `top_x + sign * floor(t * |dx| / dy)`, the same truncated division as a
/// direct computation, kept as a quotient and a remainder that are stepped
/// from row to row without dividing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Edge {
    top: i32,
    bottom: i32,
    top_x: i32,
    sign: i32,
    winding: i32,
    dy: i32,
    adx: i32,
    /// `floor(t * adx / dy)` and its remainder, for the current row.
    quotient: i32,
    remainder: i32,
    /// What a step of the sample rows adds to them.
    quotient_step: i32,
    remainder_step: i32,
}

impl Edge {
    fn x(&self) -> i32 {
        self.top_x + self.sign * self.quotient
    }

    /// Positions the edge on the sample row `sample`.
    fn start(&mut self, sample: i32, step: i32) {
        let dy = i64::from(self.dy);
        let t = i64::from(sample - self.top) * i64::from(self.adx);
        let s = i64::from(step) * i64::from(self.adx);

        self.quotient = (t / dy) as i32;
        self.remainder = (t % dy) as i32;
        self.quotient_step = (s / dy) as i32;
        self.remainder_step = (s % dy) as i32;
    }

    fn advance(&mut self) {
        self.quotient += self.quotient_step;
        self.remainder += self.remainder_step;

        if self.remainder >= self.dy {
            self.quotient += 1;
            self.remainder -= self.dy;
        }
    }
}

/// Scans a polygon from top to bottom, one sample row at a time, keeping
/// only the edges that cross the current row (an active edge list).
///
/// Every edge of the polygon is visited once when the scanner is created,
/// instead of once per sample row.
struct Scanner {
    /// Edges that start below the current row, sorted by their top.
    pending: Vec<Edge>,
    /// The next edge of `pending` to activate.
    next: usize,
    /// Edges crossing the current row, sorted by x.
    active: Vec<Edge>,
    sample: i32,
    step: i32,
    even_odd: bool,
}

impl Scanner {
    /// Prepares to scan the sample rows `first, first + step, ...` before
    /// `end` (fixed point). Takes its memory from the surface; give it back
    /// with [`Scanner::finish`].
    fn new<C: DisplayColor>(
        polygon: &Polygon<C>,
        first: i32,
        end: i32,
        step: i32,
        surface: &mut Surface<'_, C>,
    ) -> Self {
        let (mut pending, mut active) = surface.take_edges();
        pending.clear();
        active.clear();

        for_each_edge(polygon, |a, b| {
            let (top, bottom, winding) = if a.y < b.y {
                (a, b, 1)
            } else if a.y > b.y {
                (b, a, -1)
            } else {
                return;
            };

            // Rows are sampled when `top <= sample < bottom`.
            if bottom.y <= first || top.y >= end {
                return;
            }

            let dx = bottom.x - top.x;

            pending.push(Edge {
                top: top.y,
                bottom: bottom.y,
                top_x: top.x,
                sign: dx.signum(),
                winding,
                dy: bottom.y - top.y,
                adx: dx.abs(),
                quotient: 0,
                remainder: 0,
                quotient_step: 0,
                remainder_step: 0,
            });
        });

        pending.sort_unstable_by_key(|edge| edge.top);

        Self {
            pending,
            next: 0,
            active,
            sample: first,
            step,
            even_odd: polygon.even_odd,
        }
    }

    /// Calls `f` with every span `[x0, x1)` (fixed point) inside the
    /// polygon on the current sample row, according to its fill rule, then
    /// moves to the next row.
    fn spans(&mut self, mut f: impl FnMut(i32, i32)) {
        let sample = self.sample;

        self.active.retain(|edge| sample < edge.bottom);

        while let Some(edge) = self.pending.get(self.next) {
            if edge.top > sample {
                break;
            }

            let mut edge = *edge;
            self.next += 1;

            if sample < edge.bottom {
                edge.start(sample, self.step);
                self.active.push(edge);
            }
        }

        // The edges barely move between rows: insertion sort is linear on
        // an almost sorted list.
        for i in 1..self.active.len() {
            let mut j = i;

            while j > 0 && self.active[j - 1].x() > self.active[j].x() {
                self.active.swap(j - 1, j);
                j -= 1;
            }
        }

        let mut winding = 0;

        for pair in self.active.windows(2) {
            let (x, next) = (pair[0].x(), pair[1].x());

            winding += pair[0].winding;

            let inside = if self.even_odd {
                winding % 2 != 0
            } else {
                winding != 0
            };

            if inside && next > x {
                f(x, next);
            }
        }

        for edge in &mut self.active {
            edge.advance();
        }

        self.sample += self.step;
    }

    /// Gives the memory of the scanner back to the surface.
    fn finish<C: DisplayColor>(self, surface: &mut Surface<'_, C>) {
        surface.put_edges(self.pending, self.active);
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
    fn runs_between_edges_share_their_coverage() {
        // From x = 0.5 to 5.5, the lower half of row 1 and all of row 2.
        let rect = [(8, 24), (88, 24), (88, 48), (8, 48)];
        let out = render(&polygon(&rect, &[4], false, true), 6);

        assert_eq!(out[0], [0; 6]);
        assert_eq!(out[1], [64, 128, 128, 128, 128, 64]);
        assert_eq!(out[2], [128, 255, 255, 255, 255, 128]);
        assert_eq!(out[3], [0; 6]);

        // A frame: the hole is skipped, and nothing is left in the
        // accumulator for the next rows.
        let frame = px(&[
            (0, 0),
            (6, 0),
            (6, 6),
            (0, 6),
            (1, 1),
            (5, 1),
            (5, 5),
            (1, 5),
        ]);
        let out = render(&polygon(&frame, &[4, 8], true, true), 6);

        assert_eq!(out[0], [255; 6]);
        for row in &out[1..5] {
            assert_eq!(row, &[255, 0, 0, 0, 0, 255]);
        }
        assert_eq!(out[5], [255; 6]);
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

    /// The spans of a sample row computed directly, by dividing for every
    /// edge: what the scanner must reproduce.
    fn direct_spans(polygon: &Polygon<Rgb888>, sample: i32) -> Vec<(i32, i32)> {
        let mut crossings = Vec::new();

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

        let mut spans = Vec::new();
        let mut winding = 0;

        for pair in crossings.windows(2) {
            winding += pair[0].1;

            let inside = if polygon.even_odd {
                winding % 2 != 0
            } else {
                winding != 0
            };

            if inside && pair[1].0 > pair[0].0 {
                spans.push((pair[0].0, pair[1].0));
            }
        }

        spans
    }

    #[test]
    fn the_scanner_matches_direct_division() {
        // A small xorshift generator: deterministic polygons.
        let mut state = 0x2545_f491_u32;
        let mut random = |range: i32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % range as u32) as i32 - range / 2
        };

        for case in 0..200 {
            let count = 3 + (case % 9) as usize;
            let points: Vec<(i32, i32)> =
                (0..count).map(|_| (random(4000), random(4000))).collect();
            let even_odd = case % 2 == 0;
            let polygon = polygon(&points, &[count as u32], even_odd, true);

            for (first, step) in [(-2002, STEP), (-1992, ONE), (17, 3)] {
                let mut buffer = [Rgb888::BLACK; 1];
                let area = Rectangle::new(Point::zero(), Size::new(1, 1));
                let mut surface = Surface::new(&mut buffer, area);
                let mut scanner =
                    Scanner::new(&polygon, first, 2100, step, &mut surface);

                let mut sample = first;

                while sample < 2100 {
                    let mut spans = Vec::new();
                    scanner.spans(|a, b| spans.push((a, b)));

                    assert_eq!(
                        spans,
                        direct_spans(&polygon, sample),
                        "case {case}, sample {sample}"
                    );

                    sample += step;
                }

                scanner.finish(&mut surface);
            }
        }
    }
}
