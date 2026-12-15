//! Turning polylines into fillable contours: dashing and stroking.
use alloc::vec::Vec;
use iced_graphics::geometry::{LineCap, LineDash};

/// A point in frame coordinates.
pub(crate) type P = (f32, f32);

/// A flattened sub-path.
#[derive(Debug, Clone, Default)]
pub(crate) struct Polyline {
    pub points: Vec<P>,
    pub closed: bool,
}

/// Closed contours ready to be filled with the non-zero rule.
#[derive(Debug, Clone, Default)]
pub(crate) struct Contours {
    pub points: Vec<P>,
    pub ends: Vec<u32>,
}

impl Contours {
    pub fn push(&mut self, contour: impl IntoIterator<Item = P>) {
        let start = self.points.len();
        self.points.extend(contour);

        if self.points.len() - start < 3 {
            self.points.truncate(start);
        } else {
            self.ends.push(self.points.len() as u32);
        }
    }

    /// Pushes a contour with a positive (clockwise on screen) orientation, so
    /// that overlapping stroke pieces union under the non-zero rule.
    fn push_oriented(&mut self, mut contour: Vec<P>) {
        if signed_area(&contour) < 0.0 {
            contour.reverse();
        }

        self.push(contour);
    }
}

fn signed_area(points: &[P]) -> f32 {
    let mut area = 0.0;

    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        area += a.0 * b.1 - b.0 * a.1;
    }

    area
}

fn length(a: P, b: P) -> f32 {
    libm::sqrtf((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1))
}

/// Splits polylines according to a dash pattern.
pub(crate) fn dash(
    polylines: Vec<Polyline>,
    dash: &LineDash<'_>,
) -> Vec<Polyline> {
    let pattern = dash.segments;

    if pattern.is_empty() || pattern.iter().all(|s| *s <= 0.0) {
        return polylines;
    }

    let mut out = Vec::new();

    for polyline in polylines {
        let mut points = polyline.points;

        if polyline.closed
            && let Some(&first) = points.first()
        {
            points.push(first);
        }

        let mut index = dash.offset % pattern.len();
        let mut left = pattern[index];
        let mut current = Polyline::default();

        if index.is_multiple_of(2)
            && let Some(&first) = points.first()
        {
            current.points.push(first);
        }

        for pair in points.windows(2) {
            let (mut a, b) = (pair[0], pair[1]);
            let mut segment = length(a, b);

            while segment > left {
                let t = left / segment;
                let split = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);

                if index.is_multiple_of(2) {
                    current.points.push(split);
                    out.push(core::mem::take(&mut current));
                } else {
                    current.points.push(split);
                }

                segment -= left;
                a = split;
                index = (index + 1) % pattern.len();
                left = pattern[index].max(0.0);
            }

            left -= segment;

            if index.is_multiple_of(2) {
                current.points.push(b);
            }
        }

        if index.is_multiple_of(2) && current.points.len() >= 2 {
            out.push(current);
        }
    }

    out
}

/// Directions of a 12-sided polygon used to approximate round joins and caps.
const CIRCLE: [P; 12] = [
    (1.0, 0.0),
    (0.866, 0.5),
    (0.5, 0.866),
    (0.0, 1.0),
    (-0.5, 0.866),
    (-0.866, 0.5),
    (-1.0, 0.0),
    (-0.866, -0.5),
    (-0.5, -0.866),
    (0.0, -1.0),
    (0.5, -0.866),
    (0.866, -0.5),
];

fn disc(contours: &mut Contours, center: P, radius: f32) {
    contours.push_oriented(
        CIRCLE
            .iter()
            .map(|(x, y)| (center.0 + x * radius, center.1 + y * radius))
            .collect(),
    );
}

/// Strokes polylines with the given `width`, producing contours to be filled
/// with the non-zero rule. Joins are always round (ADR 0009).
pub(crate) fn stroke(
    polylines: &[Polyline],
    width: f32,
    cap: LineCap,
) -> Contours {
    let mut contours = Contours::default();
    let half = width / 2.0;

    if half <= 0.0 {
        return contours;
    }

    // Joins are only visible on thick lines.
    let joins = width > 1.5;

    for polyline in polylines {
        let mut points = polyline.points.clone();
        points.dedup_by(|a, b| length(*a, *b) < 1e-3);

        if polyline.closed && points.len() > 2 {
            points.push(points[0]);
        }

        let count = points.len();

        if count < 2 {
            if let (Some(&p), LineCap::Round | LineCap::Square) =
                (points.first(), cap)
            {
                disc(&mut contours, p, half);
            }
            continue;
        }

        for (i, pair) in points.windows(2).enumerate() {
            let (mut a, mut b) = (pair[0], pair[1]);
            let len = length(a, b);
            let (dx, dy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);

            if !polyline.closed && matches!(cap, LineCap::Square) {
                if i == 0 {
                    a = (a.0 - dx * half, a.1 - dy * half);
                }
                if i == count - 2 {
                    b = (b.0 + dx * half, b.1 + dy * half);
                }
            }

            let (nx, ny) = (-dy * half, dx * half);

            contours.push_oriented(alloc::vec![
                (a.0 + nx, a.1 + ny),
                (b.0 + nx, b.1 + ny),
                (b.0 - nx, b.1 - ny),
                (a.0 - nx, a.1 - ny),
            ]);

            if joins && (i + 1 < count - 1 || polyline.closed) {
                disc(&mut contours, pair[1], half);
            }
        }

        if !polyline.closed && matches!(cap, LineCap::Round) {
            disc(&mut contours, points[0], half);
            disc(&mut contours, points[count - 1], half);
        }
    }

    contours
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[P]) -> Polyline {
        Polyline {
            points: points.to_vec(),
            closed: false,
        }
    }

    #[test]
    fn dashes_split_lines() {
        let dashed = dash(
            alloc::vec![line(&[(0.0, 0.0), (10.0, 0.0)])],
            &LineDash {
                segments: &[2.0, 3.0],
                offset: 0,
            },
        );

        let starts: Vec<f32> = dashed.iter().map(|p| p.points[0].0).collect();
        assert_eq!(starts, [0.0, 5.0]);
        assert_eq!(dashed[0].points.last().unwrap().0, 2.0);
    }

    #[test]
    fn strokes_are_quads_with_positive_orientation() {
        let contours =
            stroke(&[line(&[(0.0, 0.0), (10.0, 0.0)])], 2.0, LineCap::Butt);

        assert_eq!(contours.ends, [4]);
        assert!(signed_area(&contours.points) > 0.0);
    }
}
