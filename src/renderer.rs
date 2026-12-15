//! The [`Renderer`].
use crate::color::{DisplayColor, Paint, opaque};
use crate::convert::{self, intersect, is_empty};
use crate::primitive::{Item, Primitive, Quad};
use crate::raster::{self, Surface};

use crate::text::{DefaultFonts, FontProvider};
use alloc::vec::Vec;
use embedded_graphics::draw_target::DrawTarget;
use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;
use iced_core::renderer;

use core::fmt;
use core::marker::PhantomData;
use iced_core::{
    Background, Color, Font, Gradient, Pixels, Transformation, image,
};

/// An iced renderer that records a display list and presents it to an
/// `embedded-graphics` [`DrawTarget`].
///
/// Widgets draw into the renderer through the iced renderer traits; nothing
/// touches the display until [`Renderer::present`] replays the recorded
/// primitives, strip by strip, into a buffer provided by the caller.
///
/// `C` is the pixel color of the display, e.g. `Rgb565`. `F` chooses the
/// fonts used for text (see [`FontProvider`]).
pub struct Renderer<C, F = DefaultFonts> {
    items: Vec<Item<C>>,
    viewport: Rectangle,
    clips: Vec<Rectangle>,
    transformations: Vec<Transformation>,
    pub(crate) default_font: Font,
    pub(crate) default_size: Pixels,
    pub(crate) antialiasing: bool,
    _fonts: PhantomData<fn() -> F>,
}

impl<C: DisplayColor, F: FontProvider> Renderer<C, F> {
    /// Creates a new, empty [`Renderer`].
    ///
    /// The default text size is 16 (the 9×15 font with [`DefaultFonts`]).
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            viewport: Rectangle::zero(),
            clips: Vec::new(),
            transformations: Vec::new(),
            default_font: Font::DEFAULT,
            default_size: Pixels(16.0),
            antialiasing: true,
            _fonts: PhantomData,
        }
    }

    /// Sets the default [`Font`] of text.
    pub fn with_default_font(mut self, font: Font) -> Self {
        self.default_font = font;
        self
    }

    /// Enables or disables anti-aliasing of rounded corners, canvas paths
    /// and icons (enabled by default).
    ///
    /// Turn it off for monochrome displays, or to trade smooth edges for
    /// speed. Text uses bitmap fonts and is never anti-aliased.
    pub fn with_antialiasing(mut self, antialiasing: bool) -> Self {
        self.antialiasing = antialiasing;
        self
    }

    /// Sets the default text size. Widgets also use it to size checkboxes,
    /// togglers, pick lists...
    pub fn with_default_size(mut self, size: impl Into<Pixels>) -> Self {
        self.default_size = size.into();
        self
    }

    /// Returns the number of primitives recorded since the last reset.
    pub fn primitive_count(&self) -> usize {
        self.items.len()
    }

    /// Draws the recorded primitives into `target`.
    ///
    /// The bounding box of the target is drawn in horizontal strips as tall
    /// as `buffer` allows (`buffer.len() / width` rows): each strip is
    /// cleared with `background`, the primitives that touch it are drawn
    /// into `buffer`, and the strip is sent with
    /// [`DrawTarget::fill_contiguous`]. A buffer the size of the screen draws
    /// everything in a single strip.
    ///
    /// # Panics
    /// If `buffer` cannot hold a single row of the target.
    pub fn present<D>(
        &self,
        target: &mut D,
        buffer: &mut [C],
        background: Color,
    ) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        let area = target.bounding_box();

        if is_empty(&area) {
            return Ok(());
        }

        let width = area.size.width as usize;
        let rows = buffer.len() / width;

        assert!(rows > 0, "the strip buffer must hold at least one row");

        let rows = (rows as u32).min(area.size.height);
        let background = opaque(background);
        let bottom = area.top_left.y + area.size.height as i32;
        let mut y = area.top_left.y;

        while y < bottom {
            let height = rows.min((bottom - y) as u32);
            let strip = Rectangle::new(
                Point::new(area.top_left.x, y),
                Size::new(area.size.width, height),
            );

            let mut surface = Surface::new(buffer, strip);
            surface.clear_all(background);

            for item in &self.items {
                if !is_empty(&intersect(&item.clip, &strip)) {
                    raster::draw(item, &mut surface);
                }
            }

            target.fill_contiguous(&strip, surface.pixels().iter().copied())?;

            y += height as i32;
        }

        Ok(())
    }

    /// Returns the current clip rectangle.
    pub(crate) fn clip(&self) -> Rectangle {
        self.clips.last().copied().unwrap_or(self.viewport)
    }

    /// Returns the current transformation.
    pub(crate) fn transformation(&self) -> Transformation {
        self.transformations
            .last()
            .copied()
            .unwrap_or(Transformation::IDENTITY)
    }

    /// Records a primitive covering `bounds`, clipped to `clip` and to the
    /// current layer.
    pub(crate) fn push(
        &mut self,
        bounds: Rectangle,
        clip: Option<Rectangle>,
        primitive: Primitive<C>,
    ) {
        let mut clip_rect = intersect(&self.clip(), &bounds);

        if let Some(extra) = clip {
            clip_rect = intersect(&clip_rect, &extra);
        }

        if !is_empty(&clip_rect) {
            self.items.push(Item {
                clip: clip_rect,
                primitive,
            });
        }
    }
}

impl<C, F> fmt::Debug for Renderer<C, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Renderer")
            .field("primitives", &self.items.len())
            .field("viewport", &self.viewport)
            .finish_non_exhaustive()
    }
}

impl<C: DisplayColor, F: FontProvider> Default for Renderer<C, F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: DisplayColor, F: FontProvider> iced_core::Renderer for Renderer<C, F> {
    fn start_layer(&mut self, bounds: iced_core::Rectangle) {
        let bounds = convert::rectangle(bounds * self.transformation());
        let clip = intersect(&self.clip(), &bounds);

        self.clips.push(clip);
    }

    fn end_layer(&mut self) {
        let _ = self.clips.pop();
    }

    fn start_transformation(&mut self, transformation: Transformation) {
        let current = self.transformation();

        self.transformations.push(current * transformation);
    }

    fn end_transformation(&mut self) {
        let _ = self.transformations.pop();
    }

    fn fill_quad(
        &mut self,
        quad: renderer::Quad,
        background: impl Into<Background>,
    ) {
        let transformation = self.transformation();
        let scale = transformation.scale_factor();
        let rect = convert::rectangle(quad.bounds * transformation);

        if is_empty(&rect) {
            return;
        }

        let fill = Paint::new(match background.into() {
            Background::Color(color) => color,
            Background::Gradient(gradient) => average(&gradient),
        });

        let border_width = convert::length(quad.border.width * scale);
        let border = if border_width > 0 {
            Paint::new(quad.border.color).map(|paint| (border_width, paint))
        } else {
            None
        };

        if fill.is_none() && border.is_none() {
            return;
        }

        let max_radius = rect.size.width.min(rect.size.height) / 2;
        let radius = quad.border.radius;
        let radii = [
            radius.top_left,
            radius.top_right,
            radius.bottom_right,
            radius.bottom_left,
        ]
        .map(|r| convert::length(r * scale).min(max_radius));

        self.push(
            rect,
            None,
            Primitive::Quad(Quad {
                rect,
                radii,
                fill,
                border,
                antialias: self.antialiasing,
            }),
        );
    }

    fn reset(&mut self, new_bounds: iced_core::Rectangle) {
        self.items.clear();
        self.clips.clear();
        self.transformations.clear();
        self.viewport = convert::rectangle(new_bounds);
    }

    fn allocate_image(
        &mut self,
        handle: &image::Handle,
        callback: impl FnOnce(Result<image::Allocation, image::Error>) + 'static,
    ) {
        #[cfg(feature = "image")]
        callback(crate::image::load(handle));

        #[cfg(not(feature = "image"))]
        {
            let _ = handle;
            callback(Err(image::Error::Unsupported));
        }
    }
}

/// Approximates a gradient with the average of its color stops (ADR 0011).
fn average(gradient: &Gradient) -> Color {
    match gradient {
        Gradient::Linear(linear) => {
            let mut sum = [0.0_f32; 4];
            let mut count = 0.0;

            for stop in linear.stops.iter().flatten() {
                let c = stop.color;
                sum[0] += c.r;
                sum[1] += c.g;
                sum[2] += c.b;
                sum[3] += c.a;
                count += 1.0;
            }

            if count == 0.0 {
                Color::TRANSPARENT
            } else {
                Color::from_rgba(
                    sum[0] / count,
                    sum[1] / count,
                    sum[2] / count,
                    sum[3] / count,
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_display::TestDisplay;
    use alloc::vec::Vec;
    use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
    use iced_core::Renderer as _;
    use iced_core::{
        Border, Point as IPoint, Rectangle as IRect, Size as ISize,
    };

    fn rect(x: f32, y: f32, w: f32, h: f32) -> IRect {
        IRect::new(IPoint::new(x, y), ISize::new(w, h))
    }

    fn scene() -> Renderer<Rgb888> {
        let mut renderer = Renderer::<Rgb888>::new();
        renderer.reset(rect(0.0, 0.0, 8.0, 6.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(1.0, 1.0, 6.0, 4.0),
                border: Border {
                    color: Color::WHITE,
                    width: 1.0,
                    ..Border::default()
                },
                ..renderer::Quad::default()
            },
            Color::from_rgb8(255, 0, 0),
        );
        renderer.with_layer(rect(0.0, 0.0, 4.0, 6.0), |renderer| {
            renderer.with_translation(iced_core::Vector::new(1.0, 0.0), |r| {
                r.fill_quad(
                    renderer::Quad {
                        bounds: rect(2.0, 2.0, 4.0, 2.0),
                        ..renderer::Quad::default()
                    },
                    Color::from_rgba8(0, 0, 255, 0.5),
                );
            });
        });
        renderer
    }

    #[test]
    fn quads_layers_and_translations() {
        let renderer = scene();
        let mut display = TestDisplay::new(8, 6);
        let mut buffer = [Rgb888::BLACK; 8 * 6];

        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();

        let k = Rgb888::BLACK;
        let w = Rgb888::WHITE;
        let r = Rgb888::RED;
        let m = Rgb888::new(127, 0, 128);
        assert_eq!(
            display.pixels,
            [
                k, k, k, k, k, k, k, k, //
                k, w, w, w, w, w, w, k, //
                k, w, r, m, r, r, w, k, //
                k, w, r, m, r, r, w, k, //
                k, w, w, w, w, w, w, k, //
                k, k, k, k, k, k, k, k, //
            ]
        );
    }

    #[test]
    fn rounded_quads_with_borders() {
        let mut renderer = Renderer::<Rgb888>::new().with_antialiasing(false);
        renderer.reset(rect(0.0, 0.0, 12.0, 8.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(0.0, 0.0, 12.0, 8.0),
                border: Border {
                    color: Color::WHITE,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..renderer::Quad::default()
            },
            Color::TRANSPARENT,
        );

        let mut display = TestDisplay::new(12, 8);
        let mut buffer = [Rgb888::BLACK; 12 * 8];
        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();

        assert_eq!(
            display.ascii(),
            "\
.##########.
##........##
#..........#
#..........#
#..........#
#..........#
##........##
.##########.
"
        );
    }

    fn rounded(antialiasing: bool) -> Renderer<Rgb888> {
        let mut renderer =
            Renderer::<Rgb888>::new().with_antialiasing(antialiasing);
        renderer.reset(rect(0.0, 0.0, 12.0, 12.0));
        renderer.fill_quad(
            renderer::Quad {
                bounds: rect(0.0, 0.0, 12.0, 12.0),
                border: Border {
                    color: Color::from_rgb8(0, 255, 0),
                    width: 2.0,
                    radius: 5.0.into(),
                },
                ..renderer::Quad::default()
            },
            Color::from_rgb8(255, 0, 0),
        );
        renderer
    }

    fn present(renderer: &Renderer<Rgb888>, rows: usize) -> Vec<Rgb888> {
        let mut display = TestDisplay::new(12, 12);
        let mut buffer = alloc::vec![Rgb888::BLACK; 12 * rows];
        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        display.pixels
    }

    #[test]
    fn antialiased_corners_blend_edges_only() {
        let aliased = present(&rounded(false), 12);
        let smooth = present(&rounded(true), 12);
        let at = |pixels: &[Rgb888], x: usize, y: usize| pixels[y * 12 + x];

        // Straight edges and the inside are identical.
        for y in 5..7 {
            for x in 0..12 {
                assert_eq!(at(&smooth, x, y), at(&aliased, x, y), "{x},{y}");
            }
        }
        assert_eq!(at(&smooth, 6, 0), Rgb888::GREEN);
        assert_eq!(at(&smooth, 6, 6), Rgb888::RED);

        // The outermost corner pixel is partially covered, so dimmer than
        // the border but not black.
        let corner = at(&smooth, 1, 1);
        assert!(corner.g() > 0 && corner.g() < 255, "{corner:?}");
        assert_eq!(at(&smooth, 0, 0), Rgb888::BLACK);

        // The four corners are symmetric.
        for y in 0..12 {
            for x in 0..12 {
                assert_eq!(at(&smooth, x, y), at(&smooth, 11 - x, y));
                assert_eq!(at(&smooth, x, y), at(&smooth, x, 11 - y));
            }
        }
    }

    #[test]
    fn antialiased_strips_match_a_full_buffer() {
        let renderer = rounded(true);
        let full = present(&renderer, 12);

        for rows in 1..12 {
            assert_eq!(present(&renderer, rows), full, "{rows} rows per strip");
        }
    }

    #[test]
    fn strips_match_a_full_buffer() {
        let renderer = scene();

        let mut full = TestDisplay::new(8, 6);
        let mut buffer = [Rgb888::BLACK; 8 * 6];
        renderer
            .present(&mut full, &mut buffer, Color::BLACK)
            .unwrap();

        for rows in 1..6 {
            let mut strips = TestDisplay::new(8, 6);
            let mut buffer = alloc::vec![Rgb888::BLACK; 8 * rows];
            renderer
                .present(&mut strips, &mut buffer, Color::BLACK)
                .unwrap();

            assert_eq!(strips.pixels, full.pixels, "{rows} rows per strip");
        }
    }
}
