//! Pixel colors and alpha blending.
use crate::fixed;

use embedded_graphics::pixelcolor::{PixelColor, Rgb888, RgbColor};

/// The channels of a color as bytes, like `Color::into_rgba8` but without
/// float operations (they are emulated on the main targets).
pub(crate) fn rgba8(color: iced_core::Color) -> [u8; 4] {
    [color.r, color.g, color.b, color.a].map(fixed::unit_to_u8)
}

/// A display pixel color the renderer can draw with.
///
/// Every `embedded-graphics` color that converts to and from [`Rgb888`]
/// qualifies (`Rgb565`, `Rgb888`, `Bgr565`, `Gray8`, `BinaryColor`...).
/// Conversions go through [`Rgb888`] only when blending translucent pixels.
pub trait DisplayColor: PixelColor + From<Rgb888> + Into<Rgb888> {}

impl<C> DisplayColor for C where C: PixelColor + From<Rgb888> + Into<Rgb888> {}

/// A color in the display's pixel format plus an 8-bit coverage/opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Paint<C> {
    pub color: C,
    pub alpha: u8,
}

impl<C: DisplayColor> Paint<C> {
    /// Converts an iced [`Color`](iced_core::Color), returning `None` when it
    /// is fully transparent (nothing to draw).
    pub fn new(color: iced_core::Color) -> Option<Self> {
        let [r, g, b, a] = rgba8(color);

        (a > 0).then(|| Paint {
            color: Rgb888::new(r, g, b).into(),
            alpha: a,
        })
    }
}

/// Converts an iced [`Color`](iced_core::Color) to a display color, ignoring
/// its alpha.
pub(crate) fn opaque<C: DisplayColor>(color: iced_core::Color) -> C {
    let [r, g, b, _] = rgba8(color);

    Rgb888::new(r, g, b).into()
}

/// `a * b / 255`, rounded.
pub(crate) fn mul_u8(a: u8, b: u8) -> u8 {
    let x = u16::from(a) * u16::from(b) + 128;

    ((x + (x >> 8)) >> 8) as u8
}

/// Blends `src` over `dst` with the given alpha (`0..=255`).
pub(crate) fn blend<C: DisplayColor>(dst: C, src: C, alpha: u8) -> C {
    match alpha {
        0 => dst,
        255 => src,
        _ => mix(dst, src.into(), alpha),
    }
}

/// A color to blend over many pixels: it is converted to [`Rgb888`] once
/// instead of once per pixel.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source<C> {
    color: C,
    rgb: Rgb888,
}

impl<C: DisplayColor> Source<C> {
    pub fn new(color: C) -> Self {
        Self {
            color,
            rgb: color.into(),
        }
    }

    /// Blends the color over `dst` with the given alpha: the same as
    /// [`blend`].
    pub fn over(&self, dst: C, alpha: u8) -> C {
        match alpha {
            0 => dst,
            255 => self.color,
            _ => mix(dst, self.rgb, alpha),
        }
    }
}

fn mix<C: DisplayColor>(dst: C, s: Rgb888, alpha: u8) -> C {
    let d: Rgb888 = dst.into();

    let a = u16::from(alpha);
    let ia = 255 - a;
    let mix = |s: u8, d: u8| {
        let x = u16::from(s) * a + u16::from(d) * ia + 128;

        ((x + (x >> 8)) >> 8) as u8
    };

    Rgb888::new(mix(s.r(), d.r()), mix(s.g(), d.g()), mix(s.b(), d.b())).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mul_u8_is_exact_at_the_ends() {
        assert_eq!(mul_u8(255, 255), 255);
        assert_eq!(mul_u8(255, 0), 0);
        assert_eq!(mul_u8(128, 255), 128);
        assert_eq!(mul_u8(255, 128), 128);
    }

    #[test]
    fn blend_mixes_channels() {
        let c = blend(Rgb888::BLACK, Rgb888::WHITE, 128);
        assert_eq!(c, Rgb888::new(128, 128, 128));
        assert_eq!(blend(Rgb888::BLACK, Rgb888::RED, 255), Rgb888::RED);
        assert_eq!(blend(Rgb888::BLACK, Rgb888::RED, 0), Rgb888::BLACK);
    }

    #[test]
    fn a_source_blends_like_blend() {
        use embedded_graphics::pixelcolor::Rgb565;

        let (dst, src) = (Rgb565::new(3, 40, 9), Rgb565::new(30, 2, 17));
        let source = Source::new(src);

        for alpha in 0..=255 {
            assert_eq!(source.over(dst, alpha), blend(dst, src, alpha));
        }
    }

    #[test]
    fn transparent_colors_are_skipped() {
        assert!(Paint::<Rgb888>::new(iced_core::Color::TRANSPARENT).is_none());
    }
}
