//! Linear gradients for quad backgrounds (ADR 0021).
//!
//! A gradient is turned into a [`Ramp`] when recorded: the position along the
//! gradient is an affine function of the pixel coordinates in fixed point,
//! and the color stops are 8-bit RGBA. Drawing only adds and interpolates
//! integers.
use crate::color::{DisplayColor, mul_u8};
use crate::raster::Surface;

use alloc::vec::Vec;
use embedded_graphics::pixelcolor::Rgb888;
use iced_core::gradient::Linear;

/// One along the gradient, in fixed point.
const ONE: i64 = 1 << 16;

/// A linear gradient in screen pixels.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Ramp {
    /// The position along the gradient at the centre of pixel `(x, y)` is
    /// `(a * x + b * y + c) / ONE`, from 0 at the start to 1 at the end.
    a: i32,
    b: i32,
    c: i32,
    /// Offsets (`0..=ONE`) and RGBA colors, sorted by offset.
    stops: Vec<(u32, [u8; 4])>,
}

impl Ramp {
    /// Builds the ramp of `linear` over `bounds` (in screen pixels), like
    /// iced's renderers: the gradient line goes through the centre of the
    /// bounds at the gradient's angle and reaches their edges.
    ///
    /// Returns `None` if the gradient has no visible stop.
    pub(crate) fn new(
        linear: &Linear,
        bounds: iced_core::Rectangle,
    ) -> Option<Self> {
        let stops: Vec<_> = linear
            .stops
            .iter()
            .flatten()
            .map(|stop| {
                let offset = libm::roundf(stop.offset * ONE as f32) as u32;

                (offset.min(ONE as u32), stop.color.into_rgba8())
            })
            .collect();

        if stops.iter().all(|(_, [.., a])| *a == 0) {
            return None;
        }

        let (start, end) = linear.angle.to_distance(&bounds);
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let length2 = dx * dx + dy * dy;

        // A degenerate line (empty bounds): the first stop everywhere.
        let (a, b, c) = if length2 < 1e-6 {
            (0.0, 0.0, 0.0)
        } else {
            let scale = ONE as f32 / length2;

            (
                dx * scale,
                dy * scale,
                ((0.5 - start.x) * dx + (0.5 - start.y) * dy) * scale,
            )
        };

        Some(Self {
            a: libm::roundf(a) as i32,
            b: libm::roundf(b) as i32,
            c: libm::roundf(c) as i32,
            stops,
        })
    }

    /// Whether the color is the same along each row (a vertical gradient).
    fn is_vertical(&self) -> bool {
        self.a == 0
    }

    /// The position along the gradient at the centre of pixel `(x, y)`.
    fn at(&self, x: i32, y: i32) -> i64 {
        i64::from(self.a) * i64::from(x)
            + i64::from(self.b) * i64::from(y)
            + i64::from(self.c)
    }

    /// The color at position `t`: the first and last stops extend beyond
    /// the ends, and colors are interpolated between stops.
    fn color(&self, t: i64) -> [u8; 4] {
        let t = t.clamp(0, ONE) as u32;
        let (first, last) = (self.stops[0], self.stops[self.stops.len() - 1]);

        if t <= first.0 {
            return first.1;
        }
        if t >= last.0 {
            return last.1;
        }

        let i = self
            .stops
            .iter()
            .position(|&(offset, _)| offset > t)
            .unwrap_or(0);
        let ((o0, c0), (o1, c1)) = (self.stops[i - 1], self.stops[i]);
        // 0..=256 between the two stops.
        let f = ((t - o0) * 256 / (o1 - o0).max(1)) as i32;

        core::array::from_fn(|k| {
            let (a, b) = (i32::from(c0[k]), i32::from(c1[k]));

            (a + ((b - a) * f + 128) / 256) as u8
        })
    }

    /// Fills the row `y` from `x0` to `x1` (exclusive), each pixel with the
    /// given coverage (255 for inside the shape).
    pub(crate) fn span<C: DisplayColor>(
        &self,
        surface: &mut Surface<'_, C>,
        y: i32,
        x0: i32,
        x1: i32,
    ) {
        if x0 >= x1 {
            return;
        }

        if self.is_vertical() {
            let [r, g, b, a] = self.color(self.at(x0, y));

            if a > 0 {
                surface.set_alpha(a);
                surface.hspan(y, x0, x1, Rgb888::new(r, g, b).into());
                surface.set_alpha(255);
            }

            return;
        }

        let mut t = self.at(x0, y);

        for x in x0..x1 {
            self.pixel(surface, x, y, t, 255);
            t += i64::from(self.a);
        }
    }

    /// Blends pixel `(x, y)` with the given coverage.
    pub(crate) fn blend_pixel<C: DisplayColor>(
        &self,
        surface: &mut Surface<'_, C>,
        x: i32,
        y: i32,
        coverage: u8,
    ) {
        self.pixel(surface, x, y, self.at(x, y), coverage);
    }

    fn pixel<C: DisplayColor>(
        &self,
        surface: &mut Surface<'_, C>,
        x: i32,
        y: i32,
        t: i64,
        coverage: u8,
    ) {
        let [r, g, b, a] = self.color(t);
        let alpha = mul_u8(a, coverage);

        if alpha > 0 {
            surface.blend_pixel(x, y, Rgb888::new(r, g, b).into(), alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::{Color, Degrees, Point, Rectangle, Size};

    fn ramp(angle: f32, stops: &[(f32, Color)]) -> Ramp {
        let mut linear = Linear::new(Degrees(angle));

        for &(offset, color) in stops {
            linear = linear.add_stop(offset, color);
        }

        Ramp::new(
            &linear,
            Rectangle::new(Point::ORIGIN, Size::new(100.0, 50.0)),
        )
        .unwrap()
    }

    const BLACK_TO_WHITE: &[(f32, Color)] =
        &[(0.0, Color::BLACK), (1.0, Color::WHITE)];

    #[test]
    fn zero_degrees_goes_from_bottom_to_top() {
        // iced: 0° points up, so the start is at the bottom.
        let ramp = ramp(0.0, BLACK_TO_WHITE);

        assert!(ramp.is_vertical());
        assert_eq!(ramp.color(ramp.at(50, 49))[0], 2);
        assert_eq!(ramp.color(ramp.at(50, 0))[0], 252);
        assert_eq!(ramp.color(ramp.at(50, 25))[0], 125);
    }

    #[test]
    fn ninety_degrees_goes_from_left_to_right() {
        let ramp = ramp(90.0, BLACK_TO_WHITE);

        assert!(!ramp.is_vertical());
        assert!(ramp.color(ramp.at(0, 10))[0] < 4);
        assert!(ramp.color(ramp.at(99, 10))[0] > 251);
        // Constant along each column.
        assert_eq!(ramp.color(ramp.at(30, 0)), ramp.color(ramp.at(30, 49)));
    }

    #[test]
    fn stops_are_interpolated_and_extended() {
        let red = Color::from_rgb8(255, 0, 0);
        let blue = Color::from_rgb8(0, 0, 255);
        let ramp = ramp(90.0, &[(0.25, red), (0.75, blue)]);

        assert_eq!(ramp.color(0), [255, 0, 0, 255]);
        assert_eq!(ramp.color(ONE), [0, 0, 255, 255]);
        assert_eq!(ramp.color(ONE / 2), [128, 0, 128, 255]);
    }

    #[test]
    fn transparent_gradients_are_skipped() {
        let linear = Linear::new(Degrees(0.0))
            .add_stop(0.0, Color::TRANSPARENT)
            .add_stop(1.0, Color::TRANSPARENT);

        assert!(
            Ramp::new(
                &linear,
                Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0))
            )
            .is_none()
        );
        assert!(
            Ramp::new(
                &Linear::new(Degrees(0.0)),
                Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0))
            )
            .is_none()
        );
    }
}
