//! A minimal in-memory display for unit tests.
use alloc::vec;
use alloc::vec::Vec;
use core::convert::Infallible;
use embedded_graphics::Pixel;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{OriginDimensions, Size};
use embedded_graphics::pixelcolor::{Rgb888, RgbColor};

pub(crate) struct TestDisplay {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<Rgb888>,
}

impl TestDisplay {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![Rgb888::new(1, 2, 3); (width * height) as usize],
        }
    }

    /// Renders the pixels as ASCII art: `.` for black, `#` for anything else.
    #[allow(dead_code)]
    pub fn ascii(&self) -> alloc::string::String {
        let mut out = alloc::string::String::new();
        for row in self.pixels.chunks(self.width as usize) {
            for p in row {
                out.push(if *p == Rgb888::BLACK { '.' } else { '#' });
            }
            out.push('\n');
        }
        out
    }
}

impl OriginDimensions for TestDisplay {
    fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }
}

impl DrawTarget for TestDisplay {
    type Color = Rgb888;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0
                && p.y >= 0
                && (p.x as u32) < self.width
                && (p.y as u32) < self.height
            {
                self.pixels[(p.y as u32 * self.width + p.x as u32) as usize] =
                    c;
            }
        }
        Ok(())
    }
}
