//! Linear gradients for quad backgrounds (ADR 0021).
//!
//! A gradient is turned into a [`Ramp`] when recorded: the position along the
//! gradient is an affine function of the pixel coordinates in fixed point,
//! and the color stops are 8-bit RGBA. Drawing only adds and interpolates
//! integers, then [dithers](Dither) the color for the display format.
use crate::color::{DisplayColor, mul_u8, rgba8};
use crate::raster::Surface;

use alloc::vec::Vec;
use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
use iced_core::gradient::Linear;

/// One along the gradient, in fixed point.
const ONE: i64 = 1 << 16;

/// The 4×4 Bayer matrix: thresholds `0..16` that spread evenly in space.
const BAYER: [[u8; 4]; 4] =
    [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Ordered dithering for a display format, so gradients do not band on
/// formats with few levels per channel (RGB565 has 32 or 64).
///
/// Each 8-bit channel gets an offset from the [`BAYER`] matrix before it is
/// converted, spread over one level of the display format, so neighbouring
/// pixels pick the levels just below and above the exact color in the right
/// proportion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Dither {
    /// Per channel: the offset for threshold 0 and the size of one level,
    /// in 1/16 of an 8-bit step.
    channels: [(i32, i32); 3],
}

impl Dither {
    /// Measures the levels of `C` by converting every 8-bit value of each
    /// channel and back. Returns `None` when there is nothing to dither
    /// (8 bits per channel).
    pub(crate) fn of<C: DisplayColor>() -> Option<Self> {
        let channel = |k: usize| {
            let round_trip = |v: u8| {
                let mut rgb = [0; 3];
                rgb[k] = v;
                let back: Rgb888 =
                    C::from(Rgb888::new(rgb[0], rgb[1], rgb[2])).into();

                [back.r(), back.g(), back.b()][k]
            };

            let mut levels = 1;
            let mut first_change = None;
            let mut last = round_trip(0);

            for v in 1..=255 {
                let value = round_trip(v);

                if value != last {
                    levels += 1;
                    let _ = first_change.get_or_insert(i32::from(v));
                    last = value;
                }
            }

            // One level, in 1/16 of an 8-bit step.
            let step = (255 * 16 + (levels - 1) / 2) / (levels - 1).max(1);
            // The threshold of the first level change; offsets span
            // `[threshold - step, threshold)`, so a value `v` within a level
            // rounds up with probability `v / step`.
            let threshold = first_change.unwrap_or(255) * 16;

            (threshold - step, step)
        };

        let channels = [channel(0), channel(1), channel(2)];

        // A step of one 8-bit value: every offset rounds to 0.
        (!channels.iter().all(|&(_, step)| step <= 16))
            .then_some(Self { channels })
    }

    /// Dithers an 8-bit RGB color at pixel `(x, y)`.
    fn apply(&self, [r, g, b]: [u8; 3], x: i32, y: i32) -> Rgb888 {
        let threshold = i32::from(BAYER[(y & 3) as usize][(x & 3) as usize]);
        let channel = |value: u8, (base, step): (i32, i32)| {
            let offset = base + (2 * threshold + 1) * step / 32;

            ((i32::from(value) * 16 + offset) >> 4).clamp(0, 255) as u8
        };

        Rgb888::new(
            channel(r, self.channels[0]),
            channel(g, self.channels[1]),
            channel(b, self.channels[2]),
        )
    }
}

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
    dither: Option<Dither>,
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
        dither: Option<Dither>,
    ) -> Option<Self> {
        let stops: Vec<_> = linear
            .stops
            .iter()
            .flatten()
            .map(|stop| {
                let offset = libm::roundf(stop.offset * ONE as f32) as u32;

                (offset.min(ONE as u32), rgba8(stop.color))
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
            dither,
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
        // Only the pixels inside the clip are computed.
        let clip = surface.clip();
        let x0 = x0.max(clip.top_left.x);
        let x1 = x1.min(clip.top_left.x + clip.size.width as i32);

        if x0 >= x1
            || y < clip.top_left.y
            || y >= clip.top_left.y + clip.size.height as i32
        {
            return;
        }

        if self.is_vertical() {
            let [r, g, b, a] = self.color(self.at(x0, y));

            if a > 0 {
                // The same color along the row: only the dither pattern
                // changes, every 4 pixels.
                let colors: [C; 4] = core::array::from_fn(|i| {
                    self.output([r, g, b], i as i32, y)
                });

                surface.set_alpha(a);
                surface.hspan_pattern(y, x0, x1, &colors);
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
            surface.blend_pixel(x, y, self.output([r, g, b], x, y), alpha);
        }
    }

    /// Converts a color of the ramp at pixel `(x, y)` to the display
    /// format, dithered.
    fn output<C: DisplayColor>(&self, rgb: [u8; 3], x: i32, y: i32) -> C {
        match &self.dither {
            Some(dither) => dither.apply(rgb, x, y).into(),
            None => Rgb888::new(rgb[0], rgb[1], rgb[2]).into(),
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
            None,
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
                Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0)),
                None,
            )
            .is_none()
        );
        assert!(
            Ramp::new(
                &Linear::new(Degrees(0.0)),
                Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0)),
                None,
            )
            .is_none()
        );
    }

    /// The mean of a channel over the 4×4 dither pattern, as displayed.
    fn mean<C: DisplayColor>(dither: &Dither, value: u8, k: usize) -> f32 {
        let mut sum = 0.0;

        for y in 0..4 {
            for x in 0..4 {
                let mut rgb = [0; 3];
                rgb[k] = value;
                let shown: Rgb888 = C::from(dither.apply(rgb, x, y)).into();

                sum += f32::from([shown.r(), shown.g(), shown.b()][k]);
            }
        }

        sum / 16.0
    }

    #[test]
    fn eight_bit_channels_are_not_dithered() {
        assert_eq!(Dither::of::<Rgb888>(), None);
    }

    #[test]
    fn rgb565_dithering_averages_to_the_exact_color() {
        use embedded_graphics::pixelcolor::Rgb565;

        let dither = Dither::of::<Rgb565>().unwrap();

        for k in 0..3 {
            for value in 0..=255 {
                let mean = mean::<Rgb565>(&dither, value, k);

                assert!(
                    (mean - f32::from(value)).abs() <= 1.0,
                    "channel {k}: {value} shows as {mean}"
                );
            }
        }
    }

    #[test]
    fn monochrome_dithering_draws_gray_levels() {
        use embedded_graphics::pixelcolor::BinaryColor;

        // BinaryColor converts through luma: only the green channel alone
        // crosses its threshold, but the pattern still averages out.
        let dither = Dither::of::<BinaryColor>().unwrap();
        let half = mean::<BinaryColor>(&dither, 128, 1);

        assert!(half > 64.0 && half < 192.0, "{half}");
    }
}
