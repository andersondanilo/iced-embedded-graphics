//! Built-in icons drawn as small polygons (ADR 0007, ADR 0013).
use crate::color::{DisplayColor, Paint};
use crate::primitive::Polygon;
use crate::text::icon;

use alloc::vec::Vec;
use embedded_graphics::geometry::Point;

/// The built-in icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IconKind {
    Checkmark,
    Down,
    Up,
    Left,
    Right,
    Logo,
}

/// Contours of each icon in a 100×100 box. Contours of the same icon are
/// filled with the non-zero rule, so they may overlap.
const CHECKMARK: &[&[(i32, i32)]] = &[
    // The short stroke, the long stroke and a diamond joining them.
    &[(9, 58), (34, 83), (46, 71), (21, 46)],
    &[(47, 83), (92, 31), (78, 19), (33, 71)],
    &[(31, 77), (40, 68), (49, 77), (40, 86)],
];
const DOWN: &[&[(i32, i32)]] = &[&[(20, 35), (80, 35), (50, 70)]];
const UP: &[&[(i32, i32)]] = &[&[(20, 65), (80, 65), (50, 30)]];
const LEFT: &[&[(i32, i32)]] = &[&[(65, 20), (65, 80), (30, 50)]];
const RIGHT: &[&[(i32, i32)]] = &[&[(35, 20), (35, 80), (70, 50)]];
const LOGO: &[&[(i32, i32)]] = &[&[(10, 50), (50, 10), (90, 50), (50, 90)]];

impl IconKind {
    /// Returns the icon drawn for a character of the icon font, if any.
    pub(crate) fn from_char(c: char) -> Option<Self> {
        Some(match c {
            icon::CHECKMARK => IconKind::Checkmark,
            icon::ARROW_DOWN | icon::SCROLL_DOWN => IconKind::Down,
            icon::SCROLL_UP => IconKind::Up,
            icon::SCROLL_LEFT => IconKind::Left,
            icon::SCROLL_RIGHT => IconKind::Right,
            icon::ICED_LOGO => IconKind::Logo,
            _ => return None,
        })
    }

    fn contours(self) -> &'static [&'static [(i32, i32)]] {
        match self {
            IconKind::Checkmark => CHECKMARK,
            IconKind::Down => DOWN,
            IconKind::Up => UP,
            IconKind::Left => LEFT,
            IconKind::Right => RIGHT,
            IconKind::Logo => LOGO,
        }
    }

    /// Builds the polygon of the icon in a square at `origin` with the given
    /// `side`, both in fixed point.
    pub(crate) fn polygon<C: DisplayColor>(
        self,
        origin: Point,
        side: i32,
        paint: Paint<C>,
        antialias: bool,
    ) -> Polygon<C> {
        let mut points = Vec::new();
        let mut ends = Vec::new();

        for contour in self.contours() {
            let start = points.len();

            points.extend(contour.iter().map(|&(x, y)| {
                origin + Point::new(x * side / 100, y * side / 100)
            }));

            // Same orientation everywhere, so overlaps union.
            if signed_area(&points[start..]) < 0 {
                points[start..].reverse();
            }

            ends.push(points.len() as u32);
        }

        Polygon {
            points: points.into(),
            ends: ends.into(),
            even_odd: false,
            antialias,
            paint,
            layer_clip: embedded_graphics::primitives::Rectangle::zero(),
        }
    }
}

fn signed_area(points: &[Point]) -> i64 {
    let mut area = 0;

    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        area +=
            i64::from(a.x) * i64::from(b.y) - i64::from(b.x) * i64::from(a.y);
    }

    area
}
