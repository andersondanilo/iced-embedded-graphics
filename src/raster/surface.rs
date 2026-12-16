use crate::color::{DisplayColor, blend, mul_u8};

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
    /// Reusable memory for rasterizers (e.g. coverage accumulation).
    scratch: Vec<i32>,
    /// Reusable edge lists for the polygon scanner.
    edges: (Vec<Edge>, Vec<Edge>),
}

impl<'a, C: DisplayColor> Surface<'a, C> {
    /// Creates a [`Surface`] covering `area`. `buffer` must hold at least
    /// `area.size.width * area.size.height` pixels.
    pub fn new(buffer: &'a mut [C], area: Rectangle) -> Self {
        debug_assert!(
            buffer.len() >= (area.size.width * area.size.height) as usize
        );

        Self {
            buffer,
            area,
            clip: area,
            alpha: 255,
            scratch: Vec::new(),
            edges: (Vec::new(), Vec::new()),
        }
    }

    /// Sets the clip rectangle (in screen coordinates) and the opacity of
    /// the following draw calls.
    pub fn set_state(&mut self, clip: &Rectangle, alpha: u8) {
        self.clip = intersect(clip, &self.area);
        self.alpha = alpha;
    }

    /// Sets the opacity of the following draw calls, keeping the clip.
    /// Returns the current clip rectangle (always inside the surface).
    pub fn clip(&self) -> Rectangle {
        self.clip
    }

    /// Takes the scratch memory; give it back with [`Self::put_scratch`].
    pub fn take_scratch(&mut self) -> Vec<i32> {
        core::mem::take(&mut self.scratch)
    }

    /// Returns scratch memory taken with [`Self::take_scratch`].
    pub fn put_scratch(&mut self, scratch: Vec<i32>) {
        self.scratch = scratch;
    }

    /// Takes the edge lists of the polygon scanner; give them back with
    /// [`Self::put_edges`].
    pub fn take_edges(&mut self) -> (Vec<Edge>, Vec<Edge>) {
        core::mem::take(&mut self.edges)
    }

    /// Returns edge lists taken with [`Self::take_edges`].
    pub fn put_edges(&mut self, pending: Vec<Edge>, active: Vec<Edge>) {
        self.edges = (pending, active);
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
        let clip = self.clip;

        if is_empty(&clip)
            || y < clip.top_left.y
            || y >= clip.top_left.y + clip.size.height as i32
        {
            return;
        }

        let x0 = x0.max(clip.top_left.x);
        let x1 = x1.min(clip.top_left.x + clip.size.width as i32);

        if x0 >= x1 {
            return;
        }

        let start = self.index(Point::new(x0, y));

        for (i, x) in (x0..x1).enumerate() {
            let color = colors[(x & 3) as usize];

            if self.alpha == 255 {
                self.buffer[start + i] = color;
            } else {
                self.put(start + i, color);
            }
        }
    }

    /// Fills a horizontal span `[x0, x1)` at row `y`, clipped.
    pub fn hspan(&mut self, y: i32, x0: i32, x1: i32, color: C) {
        let clip = self.clip;

        if is_empty(&clip)
            || y < clip.top_left.y
            || y >= clip.top_left.y + clip.size.height as i32
        {
            return;
        }

        let x0 = x0.max(clip.top_left.x);
        let x1 = x1.min(clip.top_left.x + clip.size.width as i32);

        if x0 >= x1 {
            return;
        }

        let start = self.index(Point::new(x0, y));
        let end = start + (x1 - x0) as usize;

        if self.alpha == 255 {
            self.buffer[start..end].fill(color);
        } else {
            for i in start..end {
                self.put(i, color);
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
