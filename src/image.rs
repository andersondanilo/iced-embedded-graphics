//! Raster images: raw pixels, RGBA, BMP and QOI (ADR 0010).
use crate::color::{DisplayColor, mul_u8};
use crate::convert;
use crate::primitive::{Image, Primitive};
use crate::raster::Surface;
use crate::renderer::Renderer;
use crate::text::FontProvider;

use embedded_graphics::geometry::{OriginDimensions, Point};
use embedded_graphics::image::GetPixel;
use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
use embedded_graphics::primitives::Rectangle;
use iced_core::image::{self, Format, Handle};
use iced_core::{Rectangle as IRect, Size};

impl<C: DisplayColor, F: FontProvider> image::Renderer for Renderer<C, F> {
    type Handle = Handle;

    fn load_image(
        &self,
        handle: &Handle,
    ) -> Result<image::Allocation, image::Error> {
        load(handle)
    }

    fn measure_image(&self, handle: &Handle) -> Option<Size<u32>> {
        measure(handle).ok()
    }

    fn draw_image(
        &mut self,
        image: image::Image<Handle>,
        bounds: IRect,
        clip_bounds: IRect,
    ) {
        let transformation = self.transformation();
        let rect = convert::rectangle(bounds * transformation);
        let clip = convert::rectangle(clip_bounds * transformation);
        let opacity =
            convert::length(image.opacity.clamp(0.0, 1.0) * 255.0) as u8;

        if opacity == 0 || measure(&image.handle).is_err() {
            return;
        }

        self.push(
            rect,
            Some(clip),
            Primitive::Image(Image {
                handle: image.handle,
                rect,
                opacity,
            }),
        );
    }
}

/// Checks that the image can be drawn and returns an allocation for it.
pub(crate) fn load(handle: &Handle) -> Result<image::Allocation, image::Error> {
    let size = measure(handle)?;

    // SAFETY: every `Handle` keeps its pixel data in memory (`Bytes`, often
    // `'static` data in flash), and images are decoded while drawing, so the
    // handle is "allocated" as soon as its size is known. See ADR 0010.
    #[allow(unsafe_code)]
    Ok(unsafe { image::allocate(handle, size) })
}

/// Returns the size of an image, validating its data.
pub(crate) fn measure(handle: &Handle) -> Result<Size<u32>, image::Error> {
    let size = match handle {
        Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } => {
            check(pixels.len(), Format::Rgba8888.row_bytes(*width), *height)?;
            Size::new(*width, *height)
        }
        Handle::Raw {
            width,
            height,
            format,
            pixels,
            ..
        } => {
            check(pixels.len(), format.row_bytes(*width), *height)?;
            Size::new(*width, *height)
        }
        Handle::Bytes(_, bytes) => match Encoded::parse(bytes)? {
            Encoded::Bmp(bmp) => size(&bmp),
            Encoded::Qoi(qoi) => size(&qoi),
        },
    };

    if size.width == 0 || size.height == 0 {
        Err(image::Error::Empty)
    } else {
        Ok(size)
    }
}

fn size(image: &impl OriginDimensions) -> Size<u32> {
    let size = image.size();

    Size::new(size.width, size.height)
}

fn check(len: usize, row_bytes: u32, height: u32) -> Result<(), image::Error> {
    if len < row_bytes as usize * height as usize {
        Err(image::Error::Invalid(alloc::rc::Rc::new(TooShort)))
    } else {
        Ok(())
    }
}

#[derive(Debug)]
struct TooShort;

impl core::fmt::Display for TooShort {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("the pixel data is shorter than the image")
    }
}

impl core::error::Error for TooShort {}

#[derive(Debug)]
struct Unsupported;

impl core::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("unsupported encoding (only BMP and QOI are supported)")
    }
}

impl core::error::Error for Unsupported {}

/// An encoded image.
enum Encoded<'a> {
    Bmp(tinybmp::Bmp<'a, Rgb888>),
    Qoi(tinyqoi::Qoi<'a>),
}

impl<'a> Encoded<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, image::Error> {
        let invalid = || image::Error::Invalid(alloc::rc::Rc::new(Unsupported));

        if bytes.starts_with(b"BM") {
            tinybmp::Bmp::from_slice(bytes)
                .map(Encoded::Bmp)
                .map_err(|_| invalid())
        } else if bytes.starts_with(b"qoif") {
            tinyqoi::Qoi::new(bytes)
                .map(Encoded::Qoi)
                .map_err(|_| invalid())
        } else {
            Err(invalid())
        }
    }
}

/// Draws an [`Image`] scaled to its rectangle with nearest neighbour
/// sampling, clipped to `clip`.
pub(crate) fn draw<C: DisplayColor>(
    image: &Image,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    let Ok(size) = measure(&image.handle) else {
        return;
    };

    let mapping = Mapping::new(size, image.rect, clip);
    let Some((first_row, last_row)) = mapping.source_rows() else {
        return;
    };

    surface.set_state(clip, image.opacity);

    let mut put = |sx: u32, sy: u32, color: Rgb888, alpha: u8| {
        mapping.fill(surface, sx, sy, color, alpha, image.opacity);
    };

    match &image.handle {
        Handle::Rgba { width, pixels, .. } => {
            for sy in first_row..=last_row {
                for sx in 0..*width {
                    let i = ((sy * width + sx) * 4) as usize;
                    let p = &pixels[i..i + 4];
                    put(sx, sy, Rgb888::new(p[0], p[1], p[2]), p[3]);
                }
            }
        }
        Handle::Raw {
            width,
            format,
            pixels,
            ..
        } => {
            let row_bytes = format.row_bytes(*width) as usize;

            for sy in first_row..=last_row {
                let row = &pixels[sy as usize * row_bytes..][..row_bytes];

                for sx in 0..*width {
                    let (color, alpha) = raw_pixel(*format, row, sx as usize);
                    put(sx, sy, color, alpha);
                }
            }
        }
        Handle::Bytes(_, bytes) => match Encoded::parse(bytes) {
            Ok(Encoded::Bmp(bmp)) => {
                for sy in first_row..=last_row {
                    for sx in 0..size.width {
                        if let Some(color) =
                            bmp.pixel(Point::new(sx as i32, sy as i32))
                        {
                            put(sx, sy, color, 255);
                        }
                    }
                }
            }
            Ok(Encoded::Qoi(qoi)) => {
                // QOI is a stream: decode up to the last visible row.
                let width = size.width;

                for (i, color) in qoi.pixels().enumerate() {
                    let (sx, sy) = (i as u32 % width, i as u32 / width);

                    if sy > last_row {
                        break;
                    }

                    if sy >= first_row {
                        put(sx, sy, color, 255);
                    }
                }
            }
            Err(_) => {}
        },
    }
}

fn raw_pixel(format: Format, row: &[u8], x: usize) -> (Rgb888, u8) {
    match format {
        Format::Rgba8888 => {
            let p = &row[x * 4..x * 4 + 4];
            (Rgb888::new(p[0], p[1], p[2]), p[3])
        }
        Format::Rgb888 => {
            let p = &row[x * 3..x * 3 + 3];
            (Rgb888::new(p[0], p[1], p[2]), 255)
        }
        Format::Rgb565Le | Format::Rgb565Be => {
            let bytes = [row[x * 2], row[x * 2 + 1]];
            let v = if format == Format::Rgb565Le {
                u16::from_le_bytes(bytes)
            } else {
                u16::from_be_bytes(bytes)
            };
            let r = ((v >> 11) & 0x1f) as u8;
            let g = ((v >> 5) & 0x3f) as u8;
            let b = (v & 0x1f) as u8;

            (
                Rgb888::new(r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2),
                255,
            )
        }
        Format::Gray8 => (Rgb888::new(row[x], row[x], row[x]), 255),
        Format::BinaryColor => {
            let on = row[x / 8] & (0x80 >> (x % 8)) != 0;
            (if on { Rgb888::WHITE } else { Rgb888::BLACK }, 255)
        }
    }
}

/// Maps source pixels to blocks of destination pixels.
struct Mapping {
    source: Size<u32>,
    rect: Rectangle,
    clip: Rectangle,
}

impl Mapping {
    fn new(source: Size<u32>, rect: Rectangle, clip: &Rectangle) -> Self {
        Self {
            source,
            rect,
            clip: convert::intersect(clip, &rect),
        }
    }

    /// The destination span `[start, end)` covered by source index `i` along
    /// an axis of `source` pixels mapped to `dest` pixels starting at `origin`.
    fn span(i: u32, source: u32, dest: u32, origin: i32) -> (i32, i32) {
        let start = u64::from(i) * u64::from(dest) / u64::from(source);
        let end = (u64::from(i) + 1) * u64::from(dest) / u64::from(source);

        (origin + start as i32, origin + end as i32)
    }

    /// The source rows that map into the visible destination rows.
    fn source_rows(&self) -> Option<(u32, u32)> {
        if convert::is_empty(&self.clip) {
            return None;
        }

        let dest = u64::from(self.rect.size.height);
        let source = u64::from(self.source.height);
        let top = (self.clip.top_left.y - self.rect.top_left.y) as u64;
        let bottom = top + u64::from(self.clip.size.height) - 1;

        let first = (top * source / dest) as u32;
        let last =
            ((bottom * source / dest) as u32).min(self.source.height - 1);

        Some((first, last))
    }

    fn fill<C: DisplayColor>(
        &self,
        surface: &mut Surface<'_, C>,
        sx: u32,
        sy: u32,
        color: Rgb888,
        alpha: u8,
        opacity: u8,
    ) {
        let alpha = mul_u8(alpha, opacity);

        if alpha == 0 {
            return;
        }

        let (x0, x1) = Self::span(
            sx,
            self.source.width,
            self.rect.size.width,
            self.rect.top_left.x,
        );
        let (y0, y1) = Self::span(
            sy,
            self.source.height,
            self.rect.size.height,
            self.rect.top_left.y,
        );

        if x0 == x1 || y0 == y1 {
            return;
        }

        surface.set_alpha(alpha);

        for y in y0..y1 {
            surface.hspan(y, x0, x1, C::from(color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_display::TestDisplay;
    use alloc::vec;
    use alloc::vec::Vec;
    use iced_core::Renderer as _;
    use iced_core::image::Renderer as _;
    use iced_core::{Bytes, Color, Point as IPoint};

    fn rect(w: f32, h: f32) -> IRect {
        IRect::new(IPoint::ORIGIN, iced_core::Size::new(w, h))
    }

    fn render(handle: Handle, w: u32, h: u32) -> Vec<Rgb888> {
        let mut renderer = Renderer::<Rgb888>::new();
        renderer.reset(rect(w as f32, h as f32));
        renderer.draw_image(
            image::Image::new(handle),
            rect(w as f32, h as f32),
            rect(w as f32, h as f32),
        );

        let mut display = TestDisplay::new(w, h);
        let mut buffer = vec![Rgb888::BLACK; (w * 2) as usize];
        renderer
            .present(&mut display, &mut buffer, Color::BLACK)
            .unwrap();
        display.pixels
    }

    const R: Rgb888 = Rgb888::RED;
    const G: Rgb888 = Rgb888::GREEN;
    const B: Rgb888 = Rgb888::BLUE;
    const W: Rgb888 = Rgb888::WHITE;

    #[test]
    fn raw_rgb565_scales_up() {
        let px = |c: u16| c.to_le_bytes();
        let data: Vec<u8> = [0xf800, 0x07e0, 0x001f, 0xffff]
            .into_iter()
            .flat_map(px)
            .collect();
        let handle =
            Handle::from_raw(2, 2, Format::Rgb565Le, Bytes::from(data));

        assert_eq!(
            render(handle, 4, 4),
            [R, R, G, G, R, R, G, G, B, B, W, W, B, B, W, W]
        );
    }

    #[test]
    fn rgba_blends_alpha() {
        let handle =
            Handle::from_rgba(1, 1, Bytes::from(vec![255, 255, 255, 128]));

        assert_eq!(render(handle, 1, 1), [Rgb888::new(128, 128, 128)]);
    }

    #[test]
    fn decodes_bmp() {
        // 2x1, 24 bpp, bottom-up, rows padded to 4 bytes.
        let mut bmp = Vec::new();
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&(54u32 + 8).to_le_bytes());
        bmp.extend_from_slice(&[0; 4]);
        bmp.extend_from_slice(&54u32.to_le_bytes());
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&2i32.to_le_bytes());
        bmp.extend_from_slice(&1i32.to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&24u16.to_le_bytes());
        bmp.extend_from_slice(&[0; 4]);
        bmp.extend_from_slice(&8u32.to_le_bytes());
        bmp.extend_from_slice(&[0; 16]);
        bmp.extend_from_slice(&[0, 0, 255, 255, 0, 0, 0, 0]);

        let handle = Handle::from_bytes(Bytes::from(bmp));
        let renderer = Renderer::<Rgb888>::new();

        assert_eq!(renderer.measure_image(&handle), Some(Size::new(2, 1)));
        assert_eq!(render(handle, 2, 1), [R, B]);
    }

    #[test]
    fn decodes_qoi() {
        let mut qoi = Vec::new();
        qoi.extend_from_slice(b"qoif");
        qoi.extend_from_slice(&2u32.to_be_bytes());
        qoi.extend_from_slice(&1u32.to_be_bytes());
        qoi.extend_from_slice(&[3, 0]);
        qoi.extend_from_slice(&[0xfe, 0, 255, 0, 0xfe, 255, 255, 255]);
        qoi.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);

        assert_eq!(render(Handle::from_bytes(Bytes::from(qoi)), 2, 1), [G, W]);
    }

    #[test]
    fn rejects_unknown_encodings() {
        let renderer = Renderer::<Rgb888>::new();
        let handle = Handle::from_bytes(Bytes::from_static(b"\x89PNG...."));

        assert!(renderer.load_image(&handle).is_err());
        assert_eq!(renderer.measure_image(&handle), None);
    }
}
