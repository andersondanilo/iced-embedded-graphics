//! Filled shapes for the extra widgets: [`Path`] and the [`Renderer`]
//! trait that fills it (ADR 0024).
use crate::color::DisplayColor;
use crate::fixed;
use crate::text::FontProvider;

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::f32::consts::TAU;
use iced_core::{Color, Point, Radians, Vector};

/// A renderer that can fill [`Path`]s.
///
/// The extra widgets draw their arcs, circles and needles with it. The
/// crate's [`Renderer`](crate::Renderer) implements it; custom widgets may
/// use it too.
pub trait Renderer: iced_core::Renderer {
    /// Fills `path` with `color`, clipped to the current layer.
    ///
    /// Overlapping contours of the path are filled once (non-zero rule).
    fn fill_path(&mut self, path: &Path, color: Color);
}

impl<C: DisplayColor, F: FontProvider> Renderer for crate::Renderer<C, F> {
    fn fill_path(&mut self, path: &Path, color: Color) {
        if path.ends.is_empty() {
            return;
        }

        self.fill_polygon(
            path.points.iter().map(|p| (p.x, p.y)),
            Rc::from(path.ends.as_slice()),
            false,
            color,
            None,
        );
    }
}

/// How the ends of an arc look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cap {
    /// The band stops square at the end angles.
    Butt,
    /// The band ends in half circles.
    #[default]
    Round,
}

/// A set of closed contours in logical coordinates, filled with the
/// non-zero rule.
///
/// Every contour is turned the same way when it is added, so contours that
/// overlap (an arc and its round caps, the segments of a polyline) are
/// filled once.
///
/// Arcs and circles put their vertices on a grid of absolute angles (the
/// multiples of a step that keeps chords within 0.15 px of the circle) plus
/// their exact ends. When the end of an arc moves, only the vertices next
/// to it change, so damage tracking only resends the strips around it (ADR
/// 0017, ADR 0024).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Path {
    points: Vec<Point>,
    ends: Vec<u32>,
}

impl Path {
    /// Creates an empty [`Path`].
    pub fn new() -> Self {
        Self::default()
    }

    /// A circle.
    pub fn circle(center: Point, radius: f32) -> Self {
        let mut path = Self::new();
        path.push_circle(center, radius);
        path
    }

    /// A band of `width` along the circle of `radius` around `center`,
    /// from the angle `start` to `end` (clockwise on screen, 0 pointing
    /// right). See [`Path::push_arc`].
    pub fn arc(
        center: Point,
        radius: f32,
        width: f32,
        start: impl Into<Radians>,
        end: impl Into<Radians>,
        cap: Cap,
    ) -> Self {
        let mut path = Self::new();
        path.push_arc(center, radius, width, start, end, cap);
        path
    }

    /// A straight line of `width` with square ends.
    pub fn line(from: Point, to: Point, width: f32) -> Self {
        let mut path = Self::new();
        path.push_line(from, to, width);
        path
    }

    /// Lines of `width` through `points`, with round joins and ends.
    pub fn polyline(points: &[Point], width: f32) -> Self {
        let mut path = Self::new();
        path.push_polyline(points, width);
        path
    }

    /// A polygon through `points`.
    pub fn polygon(points: impl IntoIterator<Item = Point>) -> Self {
        let mut path = Self::new();
        path.push_polygon(points);
        path
    }

    /// The vertices of every contour, one contour after the other.
    pub fn points(&self) -> &[Point] {
        &self.points
    }

    /// The end index (exclusive) of each contour in [`points`](Self::points).
    pub fn ends(&self) -> &[u32] {
        &self.ends
    }

    /// Returns `true` if the path has no contours.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Adds a closed polygon through `points`. Polygons with less than three
    /// points are ignored.
    pub fn push_polygon(&mut self, points: impl IntoIterator<Item = Point>) {
        let start = self.points.len();
        self.points.extend(points);

        let contour = &mut self.points[start..];

        if contour.len() < 3 {
            self.points.truncate(start);
            return;
        }

        // Turn every contour the same way (positive area with y down:
        // clockwise on screen) so that overlaps fill once.
        if signed_area(contour) < 0.0 {
            contour.reverse();
        }

        self.ends.push(self.points.len() as u32);
    }

    /// Adds a closed polygon whose `points` already turn clockwise on
    /// screen, like the ones made of growing angles.
    fn push_clockwise(&mut self, points: impl IntoIterator<Item = Point>) {
        let start = self.points.len();
        self.points.extend(points);

        if self.points.len() - start < 3 {
            self.points.truncate(start);
            return;
        }

        debug_assert!(signed_area(&self.points[start..]) >= 0.0);

        self.ends.push(self.points.len() as u32);
    }

    /// Adds a circle.
    pub fn push_circle(&mut self, center: Point, radius: f32) {
        self.push_disc(Origin::new(center), radius);
    }

    fn push_disc(&mut self, origin: Origin, radius: f32) {
        if !positive(radius) {
            return;
        }

        let n = i64::from(divisions(radius));
        let step = fixed::TURN / n;
        let radius = fixed::to_q16(radius);

        self.push_clockwise(
            (0..n).map(|k| origin.along(radius, Direction::of_turns(k * step))),
        );
    }

    /// Adds a band of `width` centred on the circle of `radius` around
    /// `center`, from the angle `start` to `end`.
    ///
    /// Angles grow clockwise on screen, from 0 pointing right; `end` may be
    /// smaller than `start`, and a sweep of a full turn or more draws a
    /// ring. With [`Cap::Round`], the ends are half circles.
    pub fn push_arc(
        &mut self,
        center: Point,
        radius: f32,
        width: f32,
        start: impl Into<Radians>,
        end: impl Into<Radians>,
        cap: Cap,
    ) {
        let (mut start, mut end) = (start.into().0, end.into().0);

        if end < start {
            core::mem::swap(&mut start, &mut end);
        }

        if !positive(width) || !positive(radius) || !start.is_finite() {
            return;
        }

        let full = end - start >= TAU;
        let outer = radius + width / 2.0;
        let inner = (radius - width / 2.0).max(0.0);

        // From here on everything is fixed point: floats are emulated on
        // the main targets, and an arc has many vertices.
        let from = fixed::turns(start);
        let to = if full {
            from + fixed::TURN
        } else {
            fixed::turns(end)
        };
        let step = fixed::TURN / i64::from(divisions(outer));
        // The direction of every angle, computed once for both sides of
        // the band (and for the caps).
        let directions: Vec<Direction> =
            grid(from, to, step).map(Direction::of_turns).collect();
        let origin = Origin::new(center);
        let (outer, inner) = (fixed::to_q16(outer), fixed::to_q16(inner));

        let band = directions.iter().map(|&d| origin.along(outer, d));

        if inner > 0 {
            self.push_clockwise(band.chain(
                directions.iter().rev().map(|&d| origin.along(inner, d)),
            ));
        } else {
            self.push_clockwise(band.chain(core::iter::once(center)));
        }

        if cap == Cap::Round && !full {
            // The first and last directions are the ends of the arc.
            if let (Some(&first), Some(&last)) =
                (directions.first(), directions.last())
            {
                let middle = fixed::to_q16(radius);

                self.push_disc(origin.moved(middle, first), width / 2.0);
                self.push_disc(origin.moved(middle, last), width / 2.0);
            }
        }
    }

    /// Adds a straight line of `width` with square ends.
    pub fn push_line(&mut self, from: Point, to: Point, width: f32) {
        let d = to - from;
        let length = libm::sqrtf(d.x * d.x + d.y * d.y);

        if !positive(length) || !positive(width) {
            return;
        }

        let half = width / 2.0 / length;
        let n = Vector::new(-d.y * half, d.x * half);

        self.push_polygon([from + n, to + n, to - n, from - n]);
    }

    /// Adds lines of `width` through `points`, with round joins and ends.
    pub fn push_polyline(&mut self, points: &[Point], width: f32) {
        for pair in points.windows(2) {
            self.push_line(pair[0], pair[1], width);
        }

        for &point in points {
            self.push_circle(point, width / 2.0);
        }
    }
}

/// The angle between the vertices of a circle of `radius`: chords stay
/// within 0.15 px of the circle, and a whole number of steps makes a turn.
pub(crate) fn step(radius: f32) -> f32 {
    TAU / divisions(radius) as f32
}

/// The number of vertices of a circle of `radius`: the fewest that keep
/// its chords within 0.15 px of the circle, at least 8 and at most 360.
fn divisions(radius: f32) -> u32 {
    /// The tolerance (0.15) in Q46: Q16 like the radius, times Q30 like
    /// the cosine.
    const TOLERANCE: i64 = 10_555_312_046_080;

    let radius = i64::from(fixed::to_q16(radius));

    // With `n` vertices the middle of a chord is `radius · (1 - cos(π/n))`
    // away from the circle, which shrinks as `n` grows.
    let within = |n: u32| {
        let (_, cos) = fixed::sin_cos_q30((fixed::TURN / 2) as u32 / n);

        radius * i64::from((1 << 30) - cos) <= TOLERANCE
    };

    let (mut low, mut high) = (8, 360);

    while low < high {
        let middle = (low + high) / 2;

        if within(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }

    low
}

/// `start`, the multiples of `step` between `start` and `end`, and `end`
/// (fractions of a turn, see [`fixed::turns`]).
fn grid(start: i64, end: i64, step: i64) -> impl Iterator<Item = i64> + Clone {
    // Grid angles closer than this to an end are skipped.
    let gap = step / 64;
    let first = start.div_euclid(step) + 1;

    core::iter::once(start)
        .chain(
            (first..)
                .map(move |k| k * step)
                .skip_while(move |&a| a < start + gap)
                .take_while(move |&a| a < end - gap),
        )
        .chain((end > start).then_some(end))
}

/// Returns `true` if `value` is greater than zero (and not NaN).
fn positive(value: f32) -> bool {
    value > 0.0
}

/// The cosine and sine of an angle, in Q30. They are computed once for the
/// points that share an angle, which are placed with [`along`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Direction {
    cos: i32,
    sin: i32,
}

impl Direction {
    /// The direction of a fraction of a turn (see [`fixed::turns`]).
    fn of_turns(turns: i64) -> Self {
        let (sin, cos) = fixed::sin_cos_q30(turns as u32);

        Self { cos, sin }
    }

    /// The cosine and the sine.
    pub(crate) fn cos_sin(self) -> (f32, f32) {
        (fixed::from_q30(self.cos), fixed::from_q30(self.sin))
    }
}

/// The center of circles, in Q16.
#[derive(Debug, Clone, Copy)]
struct Origin {
    x: i32,
    y: i32,
}

impl Origin {
    fn new(center: Point) -> Self {
        Self {
            x: fixed::to_q16(center.x),
            y: fixed::to_q16(center.y),
        }
    }

    /// The origin `radius` (in Q16) away in a [`Direction`].
    fn moved(self, radius: i32, direction: Direction) -> Self {
        let offset = |unit: i32| {
            ((i64::from(radius) * i64::from(unit) + (1 << 29)) >> 30) as i32
        };

        Self {
            x: self.x.saturating_add(offset(direction.cos)),
            y: self.y.saturating_add(offset(direction.sin)),
        }
    }

    /// The point `radius` (in Q16) away in a [`Direction`].
    fn along(self, radius: i32, direction: Direction) -> Point {
        let Self { x, y } = self.moved(radius, direction);

        Point::new(fixed::from_q16(x), fixed::from_q16(y))
    }
}

/// The point at `angle` on the circle of `radius` around `center`.
pub(crate) fn at(center: Point, radius: f32, angle: f32) -> Point {
    along(center, radius, direction(angle))
}

/// The [`Direction`] of `angle` (radians, clockwise on screen from 0
/// pointing right).
pub(crate) fn direction(angle: f32) -> Direction {
    Direction::of_turns(fixed::turns(angle))
}

/// The point `radius` away from `center` in a [`Direction`].
pub(crate) fn along(center: Point, radius: f32, direction: Direction) -> Point {
    Origin::new(center).along(fixed::to_q16(radius), direction)
}

/// Twice the signed area of a polygon (positive: clockwise on screen).
fn signed_area(points: &[Point]) -> f32 {
    let mut area = 0.0;
    let mut previous = points[points.len() - 1];

    for &p in points {
        area += previous.x * p.y - p.x * previous.y;
        previous = p;
    }

    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::PI;

    const CENTER: Point = Point::new(120.0, 120.0);

    fn contour(path: &Path, i: usize) -> &[Point] {
        let start = if i == 0 { 0 } else { path.ends[i - 1] as usize };

        &path.points[start..path.ends[i] as usize]
    }

    #[test]
    fn steps_divide_a_turn() {
        let step = step(108.0);
        let n = TAU / step;

        assert!((n - libm::roundf(n)).abs() < 1e-3);
        // 6° at a 108 px radius, like the thermostat.
        assert!((step - PI / 30.0).abs() < 1e-4);
        assert_eq!(libm::roundf(TAU / super::step(0.1)), 8.0);
    }

    #[test]
    fn divisions_match_the_chord_tolerance() {
        // The closed form: a vertex every 2·acos(1 - tolerance / radius).
        let exact = |radius: f32| {
            let step = 2.0 * libm::acos(1.0 - 0.15 / f64::from(radius));

            core::f64::consts::TAU / step
        };

        for i in 1..1200 {
            let radius = i as f32 * 0.25;
            let exact = exact(radius);
            let n = f64::from(divisions(radius));

            // Where the closed form is (almost) a whole number, either
            // neighbour will do.
            assert!(
                n == libm::ceil(exact - 1.0e-3).clamp(8.0, 360.0)
                    || n == libm::ceil(exact + 1.0e-3).clamp(8.0, 360.0),
                "radius {radius}: {n} for {exact}"
            );
        }

        assert_eq!(divisions(0.0), 8);
        assert_eq!(divisions(1.0e9), 360);
    }

    #[test]
    fn arcs_keep_their_vertices_when_the_end_moves() {
        let a = Path::arc(CENTER, 100.0, 10.0, 2.0, 4.0, Cap::Butt);
        let b = Path::arc(CENTER, 100.0, 10.0, 2.0, 4.3, Cap::Butt);
        let (a, b) = (contour(&a, 0), contour(&b, 0));

        // The outer edge up to the old end is shared...
        let outer = a.len() / 2 - 1;
        assert_eq!(a[..outer], b[..outer]);
        // ...and so is the inner edge from the old end back to the start.
        assert_eq!(a[a.len() - outer..], b[b.len() - outer..]);
    }

    #[test]
    fn contours_turn_the_same_way() {
        let mut path = Path::arc(CENTER, 50.0, 8.0, 0.0, 3.0, Cap::Round);
        path.push_line(Point::new(10.0, 10.0), Point::new(0.0, 0.0), 2.0);
        path.push_polygon([
            Point::new(0.0, 0.0),
            Point::new(0.0, 10.0),
            Point::new(10.0, 0.0),
        ]);

        assert_eq!(path.ends.len(), 5);

        for i in 0..path.ends.len() {
            assert!(signed_area(contour(&path, i)) > 0.0, "contour {i}");
        }
    }

    #[test]
    fn full_arcs_are_rings_without_caps() {
        let ring = Path::arc(CENTER, 50.0, 8.0, 1.0, 1.0 + 7.0, Cap::Round);

        assert_eq!(ring.ends.len(), 1);
        assert!(ring.points.iter().all(|p| {
            let d = *p - CENTER;
            let r = libm::sqrtf(d.x * d.x + d.y * d.y);
            (45.9..=54.1).contains(&r)
        }));
    }

    #[test]
    fn moving_the_end_of_an_arc_damages_the_strips_around_it() {
        use crate::test_display::TestDisplay;
        use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
        use iced_core::Renderer as _;

        let mut renderer = crate::Renderer::<Rgb888>::new();
        let mut display = TestDisplay::new(240, 240);
        let mut buffer = [Rgb888::BLACK; 240 * 16];
        let mut frame = |end: f32| {
            renderer.reset(iced_core::Rectangle::with_size(
                iced_core::Size::new(240.0, 240.0),
            ));
            renderer.fill_path(
                &Path::arc(CENTER, 100.0, 10.0, 0.75 * PI, end, Cap::Round),
                Color::WHITE,
            );
            renderer
                .present_damaged(&mut display, &mut buffer, Color::BLACK)
                .unwrap()
        };

        assert_eq!(frame(2.0 * PI), 15);
        // The end moves a little on the right side: 2 of the 15 strips.
        assert!(frame(2.0 * PI + 0.05) <= 2);
    }

    #[test]
    fn degenerate_shapes_are_skipped() {
        let mut path = Path::new();
        path.push_circle(CENTER, 0.0);
        path.push_line(CENTER, CENTER, 2.0);
        path.push_arc(CENTER, 10.0, 0.0, 0.0, 1.0, Cap::Round);
        path.push_polygon([CENTER, CENTER]);

        assert!(path.is_empty());
        assert!(path.points.is_empty());
    }
}
