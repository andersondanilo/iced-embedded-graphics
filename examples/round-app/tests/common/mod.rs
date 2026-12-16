//! Shared by the round app tests: presenting with damage tracking, checked
//! against a full redraw.
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;
use embedded_graphics_simulator::SimulatorDisplay;
use iced_embedded_graphics::core::Color;
use round_app::R;

/// A display that counts the pixels sent to it.
struct Counting<'a> {
    display: &'a mut SimulatorDisplay<Rgb565>,
    pixels: usize,
}

impl OriginDimensions for Counting<'_> {
    fn size(&self) -> Size {
        self.display.size()
    }
}

impl DrawTarget for Counting<'_> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.display.draw_iter(pixels.into_iter().inspect(|_| {
            self.pixels += 1;
        }))
    }

    fn fill_contiguous<I>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.pixels += area.size.width as usize * area.size.height as usize;
        self.display.fill_contiguous(area, colors)
    }
}

/// What a damaged present sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sent {
    /// Strips sent, whole or in part.
    pub strips: usize,
    /// Pixels sent.
    pub pixels: usize,
}

impl core::ops::AddAssign for Sent {
    fn add_assign(&mut self, other: Self) {
        self.strips += other.strips;
        self.pixels += other.pixels;
    }
}

/// Presents with damage tracking, then checks that the display shows
/// exactly what a full redraw shows.
pub fn present(
    renderer: &mut R,
    display: &mut SimulatorDisplay<Rgb565>,
    buffer: &mut [Rgb565],
    background: Color,
) -> Sent {
    let mut counting = Counting { display, pixels: 0 };
    let strips = renderer
        .present_damaged(&mut counting, buffer, background)
        .unwrap();
    let pixels = counting.pixels;

    let mut full = SimulatorDisplay::<Rgb565>::new(display.size());
    renderer.present(&mut full, buffer, background).unwrap();

    let differs = display
        .bounding_box()
        .points()
        .find(|&p| display.get_pixel(p) != full.get_pixel(p));

    assert_eq!(
        differs, None,
        "the damaged display differs from a full redraw"
    );

    Sent { strips, pixels }
}
