use crate::color::{DisplayColor, Source, blend, mul_u8};

use crate::convert::{intersect, is_empty};
use crate::raster::polygon::Edge;
use alloc::vec::Vec;

use core::convert::Infallible;
use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{Dimensions, Point};
use embedded_graphics::primitives::Rectangle;

/// A strip of pixels in screen coordinates, backed by a caller provided
/// buffer.
///
/// Primitives are replayed into it with a clip rectangle and an opacity; the
/// opacity makes every drawn pixel blend over the pixel already there, which
/// is why primitives are drawn into this buffer and not directly into the
/// display (displays cannot be read back).
pub(crate) struct Surface<'a, C> {
    buffer: &'a mut [C],
    area: Rectangle,
    clip: Rectangle,
    alpha: u8,
    scratch: Scratch,
}

/// Memory that rasterizers reuse from a primitive to the next and, when a
/// [`Surface`] is created [with it](Surface::with_scratch), from a strip to
/// the next.
#[derive(Debug, Default)]
pub(crate) struct Scratch {
    /// Coverage accumulation of the polygon rasterizer.
    coverage: Vec<i32>,
    /// The edge lists of the polygon scanner.
    edges: (Vec<Edge>, Vec<Edge>),
    /// Where the decoding of a QOI image stopped in the previous strip.
    #[cfg(feature = "image")]
    pub qoi: Option<crate::image::QoiCursor>,
}

impl<'a, C: DisplayColor> Surface<'a, C> {
    /// Creates a [`Surface`] covering `area`. `buffer` must hold at least
    /// `area.size.width * area.size.height` pixels.
    #[cfg(test)]
    pub fn new(buffer: &'a mut [C], area: Rectangle) -> Self {
        Self::with_scratch(buffer, area, Scratch::default())
    }

    /// Creates a [`Surface`] like [`Surface::new`] that reuses `scratch`;
    /// take it back with [`Surface::into_scratch`].
    pub fn with_scratch(
        buffer: &'a mut [C],
        area: Rectangle,
        scratch: Scratch,
    ) -> Self {
        debug_assert!(
            buffer.len() >= (area.size.width * area.size.height) as usize
        );

        Self {
            buffer,
            area,
            clip: area,
            alpha: 255,
            scratch,
        }
    }

    /// Returns the scratch memory of the surface.
    pub fn into_scratch(self) -> Scratch {
        self.scratch
    }

    /// The scratch memory of the surface.
    #[cfg(feature = "image")]
    pub fn scratch_mut(&mut self) -> &mut Scratch {
        &mut self.scratch
    }

    /// Sets the clip rectangle (in screen coordinates) and the opacity of
    /// the following draw calls.
    pub fn set_state(&mut self, clip: &Rectangle, alpha: u8) {
        self.clip = intersect(clip, &self.area);
        self.alpha = alpha;
    }

    /// Returns the current clip rectangle (always inside the surface).
    pub fn clip(&self) -> Rectangle {
        self.clip
    }

    /// Takes the scratch memory; give it back with [`Self::put_scratch`].
    pub fn take_scratch(&mut self) -> Vec<i32> {
        core::mem::take(&mut self.scratch.coverage)
    }

    /// Returns scratch memory taken with [`Self::take_scratch`].
    pub fn put_scratch(&mut self, scratch: Vec<i32>) {
        self.scratch.coverage = scratch;
    }

    /// Takes the edge lists of the polygon scanner; give them back with
    /// [`Self::put_edges`].
    pub fn take_edges(&mut self) -> (Vec<Edge>, Vec<Edge>) {
        core::mem::take(&mut self.scratch.edges)
    }

    /// Returns edge lists taken with [`Self::take_edges`].
    pub fn put_edges(&mut self, pending: Vec<Edge>, active: Vec<Edge>) {
        self.scratch.edges = (pending, active);
    }

    /// Blends `color` over a single pixel with an extra `coverage`
    /// (`0..=255`) on top of the current opacity, if it is inside the clip.
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: C, coverage: u8) {
        let p = Point::new(x, y);

        if self.clip.contains(p) {
            let index = self.index(p);
            let pixel = &mut self.buffer[index];

            *pixel = blend(*pixel, color, mul_u8(self.alpha, coverage));
        }
    }

    /// Sets the opacity of the next spans, keeping the clip.
    pub fn set_alpha(&mut self, alpha: u8) {
        self.alpha = alpha;
    }

    /// Returns the current opacity.
    pub fn alpha(&self) -> u8 {
        self.alpha
    }

    /// The pixels of the columns `[x0, x1)` of row `y` that are inside the
    /// clip, and the column of the first one. `None` if there are none.
    ///
    /// For rasterizers that blend a row of pixels themselves; they must
    /// apply the [opacity](Self::alpha).
    pub fn span_mut(
        &mut self,
        y: i32,
        x0: i32,
        x1: i32,
    ) -> Option<(&mut [C], i32)> {
        let clip = self.clip;

        if y < clip.top_left.y || y >= clip.top_left.y + clip.size.height as i32
        {
            return None;
        }

        let x0 = x0.max(clip.top_left.x);
        let x1 = x1.min(clip.top_left.x + clip.size.width as i32);

        if x0 >= x1 {
            return None;
        }

        let start = self.index(Point::new(x0, y));

        Some((&mut self.buffer[start..start + (x1 - x0) as usize], x0))
    }

    /// Fills the whole surface, ignoring clip and opacity.
    pub fn clear_all(&mut self, color: C) {
        let len = (self.area.size.width * self.area.size.height) as usize;

        self.buffer[..len].fill(color);
    }

    /// Returns the pixels of the surface, row by row.
    #[cfg(test)]
    pub fn pixels(&self) -> &[C] {
        let len = (self.area.size.width * self.area.size.height) as usize;

        &self.buffer[..len]
    }

    #[inline]
    fn index(&self, p: Point) -> usize {
        let x = (p.x - self.area.top_left.x) as usize;
        let y = (p.y - self.area.top_left.y) as usize;

        y * self.area.size.width as usize + x
    }

    #[inline]
    fn put(&mut self, index: usize, color: C) {
        let pixel = &mut self.buffer[index];

        *pixel = blend(*pixel, color, self.alpha);
    }

    /// Fills a horizontal span `[x0, x1)` at row `y`, clipped, with
    /// `colors[x % 4]` at column `x` (a dither pattern).
    pub fn hspan_pattern(&mut self, y: i32, x0: i32, x1: i32, colors: &[C; 4]) {
        let alpha = self.alpha;

        let Some((pixels, x0)) = self.span_mut(y, x0, x1) else {
            return;
        };

        // The pattern, starting at the first column.
        let pattern: [C; 4] =
            core::array::from_fn(|i| colors[((x0 + i as i32) & 3) as usize]);

        if alpha == 255 {
            for chunk in pixels.chunks_mut(4) {
                chunk.copy_from_slice(&pattern[..chunk.len()]);
            }
        } else {
            for (i, pixel) in pixels.iter_mut().enumerate() {
                *pixel = blend(*pixel, pattern[i & 3], alpha);
            }
        }
    }

    /// Fills a horizontal span `[x0, x1)` at row `y`, clipped.
    pub fn hspan(&mut self, y: i32, x0: i32, x1: i32, color: C) {
        let alpha = self.alpha;

        let Some((pixels, _)) = self.span_mut(y, x0, x1) else {
            return;
        };

        if alpha == 255 {
            pixels.fill(color);
        } else if alpha > 0 {
            let source = Source::new(color);

            for pixel in pixels {
                *pixel = source.over(*pixel, alpha);
            }
        }
    }
}

impl<C: DisplayColor> Dimensions for Surface<'_, C> {
    fn bounding_box(&self) -> Rectangle {
        self.clip
    }
}

impl<C: DisplayColor> DrawTarget for Surface<'_, C> {
    type Color = C;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if self.clip.contains(p) {
                let index = self.index(p);
                self.put(index, color);
            }
        }

        Ok(())
    }

    fn fill_solid(
        &mut self,
        area: &Rectangle,
        color: Self::Color,
    ) -> Result<(), Self::Error> {
        let area = intersect(area, &self.clip);

        if is_empty(&area) {
            return Ok(());
        }

        let x0 = area.top_left.x;
        let x1 = x0 + area.size.width as i32;

        for y in area.rows() {
            self.hspan(y, x0, x1, color);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::geometry::Size;
    use embedded_graphics::pixelcolor::{Rgb888, RgbColor};

    #[test]
    fn fill_solid_is_clipped_to_the_strip() {
        let mut buffer = [Rgb888::BLACK; 4 * 2];
        let area = Rectangle::new(Point::new(0, 2), Size::new(4, 2));
        let mut surface = Surface::new(&mut buffer, area);

        surface
            .fill_solid(
                &Rectangle::new(Point::new(1, 0), Size::new(2, 3)),
                Rgb888::WHITE,
            )
            .unwrap();

        let w = Rgb888::WHITE;
        let b = Rgb888::BLACK;
        assert_eq!(surface.pixels(), &[b, w, w, b, b, b, b, b]);
    }

    #[test]
    fn patterns_follow_the_columns() {
        let [a, b, c, d] = [1, 2, 3, 4].map(|v| Rgb888::new(v, v, v));
        let k = Rgb888::BLACK;
        let area = Rectangle::new(Point::new(2, 0), Size::new(8, 1));

        // Columns 3..9: the pattern starts at column 3 whatever the clip.
        let mut buffer = [k; 8];
        let mut surface = Surface::new(&mut buffer, area);
        surface.hspan_pattern(0, 3, 9, &[a, b, c, d]);
        assert_eq!(surface.pixels(), &[k, d, a, b, c, d, a, k]);

        let mut buffer = [k; 8];
        let mut surface = Surface::new(&mut buffer, area);
        surface
            .set_state(&Rectangle::new(Point::new(5, 0), Size::new(2, 1)), 128);
        surface.hspan_pattern(0, 0, 20, &[Rgb888::WHITE; 4]);
        let g = Rgb888::new(128, 128, 128);
        assert_eq!(surface.pixels(), &[k, k, k, g, g, k, k, k]);
    }

    #[test]
    fn translucent_pixels_blend() {
        let mut buffer = [Rgb888::BLACK; 1];
        let area = Rectangle::new(Point::zero(), Size::new(1, 1));
        let mut surface = Surface::new(&mut buffer, area);

        surface.set_state(&area, 128);
        surface
            .draw_iter([Pixel(Point::zero(), Rgb888::WHITE)])
            .unwrap();

        assert_eq!(surface.pixels(), &[Rgb888::new(128, 128, 128)]);
    }
}
