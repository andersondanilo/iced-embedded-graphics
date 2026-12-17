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
        Handle::Bytes(_, bytes) => Encoded::parse(bytes)?.size(),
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
    fn size(&self) -> Size<u32> {
        match self {
            Encoded::Bmp(bmp) => size(bmp),
            Encoded::Qoi(qoi) => size(qoi),
        }
    }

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
///
/// Only the source rows and columns that map into the visible part of the
/// surface are read.
pub(crate) fn draw<C: DisplayColor>(
    image: &Image,
    clip: &Rectangle,
    surface: &mut Surface<'_, C>,
) {
    // Bytes are parsed once, for the size and for the pixels.
    let (size, encoded) = match &image.handle {
        Handle::Bytes(_, bytes) => match Encoded::parse(bytes) {
            Ok(encoded) => (encoded.size(), Some(encoded)),
            Err(_) => return,
        },
        handle => match measure(handle) {
            Ok(size) => (size, None),
            Err(_) => return,
        },
    };

    if size.width == 0 || size.height == 0 {
        return;
    }

    surface.set_state(clip, image.opacity);

    let Some(mapping) = Mapping::new(size, image.rect, &surface.clip()) else {
        return;
    };
    let (first_row, last_row) = mapping.rows;
    let opacity = image.opacity;

    match (&image.handle, encoded) {
        (Handle::Rgba { width, pixels, .. }, _) => {
            let row_bytes = *width as usize * 4;

            for sy in first_row..=last_row {
                let row = &pixels[sy as usize * row_bytes..][..row_bytes];

                mapping.row(surface, sy, opacity, |sx| {
                    let p = &row[sx as usize * 4..][..4];

                    Some((Rgb888::new(p[0], p[1], p[2]), p[3]))
                });
            }
        }
        (
            Handle::Raw {
                width,
                format,
                pixels,
                ..
            },
            _,
        ) => {
            let row_bytes = format.row_bytes(*width) as usize;

            for sy in first_row..=last_row {
                let row = &pixels[sy as usize * row_bytes..][..row_bytes];

                mapping.row(surface, sy, opacity, |sx| {
                    Some(raw_pixel(*format, row, sx as usize))
                });
            }
        }
        (Handle::Bytes(..), Some(Encoded::Bmp(bmp))) => {
            for sy in first_row..=last_row {
                mapping.row(surface, sy, opacity, |sx| {
                    bmp.pixel(Point::new(sx as i32, sy as i32))
                        .map(|color| (color, 255))
                });
            }
        }
        (Handle::Bytes(id, bytes), Some(Encoded::Qoi(_))) => {
            // QOI is a stream. Strips are drawn from top to bottom, so
            // the decoder goes on from where the previous strip left it
            // (ADR 0029), or starts again.
            let data = QoiCursor::stream(bytes);
            let width = u64::from(size.width);
            let first_column = u64::from(mapping.columns.0);
            let start = u64::from(first_row) * width;

            let mut cursor = surface
                .scratch_mut()
                .qoi
                .take()
                .filter(|cursor| cursor.id == *id && cursor.pixel <= start)
                .unwrap_or_else(|| QoiCursor::new(*id));
            // Where the next strip can go on from: it may start with the
            // last source row of this one (when scaling up).
            let mut checkpoint = None;

            for sy in first_row..=last_row {
                let row_start = u64::from(sy) * width;

                cursor.seek(data, row_start);

                if sy == last_row {
                    checkpoint = Some(cursor.clone());
                }

                cursor.seek(data, row_start + first_column);
                mapping.row(surface, sy, opacity, |_| {
                    cursor.next(data).map(|color| (color, 255))
                });
            }

            surface.scratch_mut().qoi = checkpoint;
        }
        (Handle::Bytes(..), None) => {}
    }
}

/// A QOI decoder that can stop and go on later: it holds a position in the
/// data of an image instead of borrowing it.
///
/// It decodes like `tinyqoi` (which still validates the header): the alpha
/// channel only takes part in the color index.
#[derive(Debug, Clone)]
pub(crate) struct QoiCursor {
    /// The image being decoded.
    id: image::Id,
    /// How many pixels were decoded.
    pixel: u64,
    /// The next byte of the stream.
    offset: usize,
    color: Rgb888,
    alpha: u8,
    /// The colors seen, by their hash.
    colors: [(Rgb888, u8); 64],
    /// Pixels left of a run of `color`.
    run: u8,
}

impl QoiCursor {
    const HEADER: usize = 14;
    const END: usize = 8;

    /// The chunks of a QOI file validated by `tinyqoi`: what follows the
    /// header, without the end marker.
    fn stream(bytes: &[u8]) -> &[u8] {
        bytes
            .get(Self::HEADER..bytes.len().saturating_sub(Self::END))
            .unwrap_or(&[])
    }

    fn new(id: image::Id) -> Self {
        Self {
            id,
            pixel: 0,
            offset: 0,
            color: Rgb888::BLACK,
            alpha: 255,
            colors: [(Rgb888::BLACK, 0); 64],
            run: 0,
        }
    }

    /// Decodes pixels until `pixel` is the next one (or the data ends).
    fn seek(&mut self, data: &[u8], pixel: u64) {
        while self.pixel < pixel {
            if self.next(data).is_none() {
                break;
            }
        }
    }

    /// Decodes the next pixel; `None` when the data ends.
    fn next(&mut self, data: &[u8]) -> Option<Rgb888> {
        let color = self.decode(data)?;

        self.pixel += 1;

        Some(color)
    }

    fn take<const N: usize>(&mut self, data: &[u8]) -> Option<[u8; N]> {
        let bytes = data.get(self.offset..self.offset + N)?;

        self.offset += N;
        bytes.try_into().ok()
    }

    fn decode(&mut self, data: &[u8]) -> Option<Rgb888> {
        if self.run > 0 {
            self.run -= 1;
            return Some(self.color);
        }

        let [byte] = self.take(data)?;
        let previous = self.color;

        match byte {
            0xfe => {
                let [r, g, b] = self.take(data)?;

                self.color = Rgb888::new(r, g, b);
            }
            0xff => {
                let [r, g, b, a] = self.take(data)?;

                self.color = Rgb888::new(r, g, b);
                self.alpha = a;
            }
            _ => match byte >> 6 {
                0b00 => {
                    (self.color, self.alpha) =
                        self.colors[usize::from(byte & 0x3f)];

                    return Some(self.color);
                }
                0b01 => {
                    let diff = |channel: u8, shift: u8| {
                        channel
                            .wrapping_add((byte >> shift) & 0x3)
                            .wrapping_sub(2)
                    };

                    self.color = Rgb888::new(
                        diff(previous.r(), 4),
                        diff(previous.g(), 2),
                        diff(previous.b(), 0),
                    );
                }
                0b10 => {
                    let [second] = self.take(data)?;
                    let dg = (byte & 0x3f).wrapping_sub(32);
                    let dr = (second >> 4).wrapping_sub(8).wrapping_add(dg);
                    let db = (second & 0x0f).wrapping_sub(8).wrapping_add(dg);

                    self.color = Rgb888::new(
                        previous.r().wrapping_add(dr),
                        previous.g().wrapping_add(dg),
                        previous.b().wrapping_add(db),
                    );
                }
                _ => {
                    self.run = byte & 0x3f;

                    return Some(self.color);
                }
            },
        }

        let hash = self
            .color
            .r()
            .wrapping_mul(3)
            .wrapping_add(self.color.g().wrapping_mul(5))
            .wrapping_add(self.color.b().wrapping_mul(7))
            .wrapping_add(self.alpha.wrapping_mul(11))
            % 64;

        self.colors[usize::from(hash)] = (self.color, self.alpha);

        Some(self.color)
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
    /// The first and last source rows that map into the visible rows.
    rows: (u32, u32),
    /// The first and last source columns that map into the visible
    /// columns.
    columns: (u32, u32),
}

impl Mapping {
    /// Maps `source` pixels to `rect`, of which only `clip` is visible.
    /// Returns `None` if nothing is.
    fn new(
        source: Size<u32>,
        rect: Rectangle,
        clip: &Rectangle,
    ) -> Option<Self> {
        let clip = convert::intersect(clip, &rect);

        if convert::is_empty(&clip) {
            return None;
        }

        let range = |offset: i32, length: u32, source: u32, dest: u32| {
            let first = u64::from(offset as u32);
            let last = first + u64::from(length) - 1;
            // Source index `i` covers `[i * dest / source, (i + 1) * dest
            // / source)`: the one that covers `d` is the first whose end
            // is after it.
            let map = |d: u64| {
                (((d + 1) * u64::from(source) - 1) / u64::from(dest)) as u32
            };

            (map(first), map(last).min(source - 1))
        };

        Some(Self {
            source,
            rect,
            rows: range(
                clip.top_left.y - rect.top_left.y,
                clip.size.height,
                source.height,
                rect.size.height,
            ),
            columns: range(
                clip.top_left.x - rect.top_left.x,
                clip.size.width,
                source.width,
                rect.size.width,
            ),
        })
    }

    /// Where source index `i` starts along an axis of `source` pixels
    /// mapped to `dest` pixels: `i * dest / source`.
    fn start(i: u32, source: u32, dest: u32) -> i32 {
        // 64-bit divisions are slow on 32-bit targets, and rarely needed.
        match i.checked_mul(dest) {
            Some(product) => (product / source) as i32,
            None => (u64::from(i) * u64::from(dest) / u64::from(source)) as i32,
        }
    }

    /// Draws the visible pixels of the source row `sy`. `pixel` is called
    /// with every visible source column, in order, and returns its color
    /// and alpha (`None`: nothing to draw).
    fn row<C: DisplayColor>(
        &self,
        surface: &mut Surface<'_, C>,
        sy: u32,
        opacity: u8,
        mut pixel: impl FnMut(u32) -> Option<(Rgb888, u8)>,
    ) {
        let (height, rows) = (self.source.height, self.rect.size.height);
        let y0 = self.rect.top_left.y + Self::start(sy, height, rows);
        let y1 = self.rect.top_left.y + Self::start(sy + 1, height, rows);

        if y0 == y1 {
            return;
        }

        let (width, columns) = (self.source.width, self.rect.size.width);
        let left = self.rect.top_left.x;
        let mut x0 = left + Self::start(self.columns.0, width, columns);

        for sx in self.columns.0..=self.columns.1 {
            let x1 = left + Self::start(sx + 1, width, columns);
            let sample = pixel(sx);

            if let Some((color, alpha)) = sample
                && x1 > x0
            {
                let alpha = mul_u8(alpha, opacity);

                if alpha > 0 {
                    let color = C::from(color);

                    surface.set_alpha(alpha);

                    for y in y0..y1 {
                        surface.hspan(y, x0, x1, color);
                    }
                }
            }

            x0 = x1;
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

    /// A QOI image of pseudo-random pixels that uses every kind of chunk.
    fn qoi(width: u32, height: u32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"qoif");
        data.extend_from_slice(&width.to_be_bytes());
        data.extend_from_slice(&height.to_be_bytes());
        data.extend_from_slice(&[4, 0]);

        let mut state = 0x9e37_79b9_u32;
        let mut random = |range: u32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state % range) as u8
        };
        let mut pixels = 0;

        while pixels < width * height {
            pixels += 1;

            match random(6) {
                0 => data.extend_from_slice(&[
                    0xfe,
                    random(256),
                    random(256),
                    random(256),
                ]),
                1 => data.extend_from_slice(&[
                    0xff,
                    random(256),
                    random(256),
                    random(256),
                    random(256),
                ]),
                2 => data.push(random(64)),
                3 => data.push(0x40 | random(64)),
                4 => data.extend_from_slice(&[0x80 | random(64), random(256)]),
                _ => {
                    let run = random(20);
                    data.push(0xc0 | run);
                    pixels += u32::from(run);
                }
            }
        }

        data.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
        data
    }

    #[test]
    fn the_qoi_cursor_decodes_like_tinyqoi() {
        let data = qoi(40, 30);
        let handle = Handle::from_bytes(Bytes::from(data.clone()));
        let reference = tinyqoi::Qoi::new(&data).unwrap();
        let stream = QoiCursor::stream(&data);
        let mut cursor = QoiCursor::new(handle.id());

        for (i, expected) in reference.pixels().take(40 * 30).enumerate() {
            assert_eq!(cursor.next(stream), Some(expected), "pixel {i}");
        }

        // Seeking decodes up to a pixel.
        let mut cursor = QoiCursor::new(handle.id());
        cursor.seek(stream, 777);
        assert_eq!(cursor.next(stream), reference.pixels().nth(777));
    }

    /// Draws `handle` scaled to `w`×`h` at (1, 1) of a larger display, in
    /// strips of `rows` rows, sending only the columns `[x0, x1)`.
    fn render_strips(
        handle: &Handle,
        (w, h): (u32, u32),
        rows: u32,
        (x0, x1): (i32, i32),
    ) -> Vec<Rgb888> {
        let size = Size::new(w + 2, h + 2);
        let mut renderer = Renderer::<Rgb888>::new();
        renderer.reset(rect(size.width as f32, size.height as f32));

        let bounds = IRect::new(
            IPoint::new(1.0, 1.0),
            iced_core::Size::new(w as f32, h as f32),
        );
        renderer.draw_image(image::Image::new(handle.clone()), bounds, bounds);

        let mut pixels =
            vec![Rgb888::BLACK; (size.width * size.height) as usize];
        let mut buffer = vec![Rgb888::BLACK; (size.width * rows) as usize];
        let mut scratch = crate::raster::Scratch::default();

        for top in (0..size.height).step_by(rows as usize) {
            let strip = Rectangle::new(
                Point::new(x0, top as i32),
                embedded_graphics::geometry::Size::new(
                    (x1 - x0) as u32,
                    rows.min(size.height - top),
                ),
            );
            let len = (strip.size.width * strip.size.height) as usize;
            let mut surface = Surface::with_scratch(
                &mut buffer[..len],
                strip,
                core::mem::take(&mut scratch),
            );

            for item in renderer.items() {
                crate::raster::draw(item, &mut surface);
            }

            scratch = surface.into_scratch();

            for (i, pixel) in buffer[..len].iter().enumerate() {
                let x = x0 as u32 + i as u32 % strip.size.width;
                let y = top + i as u32 / strip.size.width;

                pixels[(y * size.width + x) as usize] = *pixel;
            }

            buffer.fill(Rgb888::BLACK);
        }

        pixels
    }

    #[test]
    fn strips_and_columns_match_a_full_buffer() {
        let data = qoi(13, 9);
        let reference = tinyqoi::Qoi::new(&data).unwrap();
        let raw: Vec<u8> = reference
            .pixels()
            .take(13 * 9)
            .flat_map(|c| [c.r(), c.g(), c.b()])
            .collect();

        let handles = [
            Handle::from_bytes(Bytes::from(data.clone())),
            Handle::from_raw(13, 9, Format::Rgb888, Bytes::from(raw)),
        ];

        // Scaled up, at its size and scaled down.
        for (w, h) in [(30, 31), (13, 9), (7, 4)] {
            let full =
                render_strips(&handles[1], (w, h), h + 2, (0, w as i32 + 2));

            // Source pixel `i` covers `[i * dest / source, (i + 1) * dest /
            // source)` along each axis.
            let source_of = |d: u32, dest: u32, source: u32| {
                (0..source).find(|i| (i + 1) * dest / source > d).unwrap()
            };

            for y in 0..h {
                for x in 0..w {
                    let (sx, sy) = (source_of(x, w, 13), source_of(y, h, 9));
                    let source = reference
                        .pixels()
                        .nth((sy * 13 + sx) as usize)
                        .unwrap();

                    assert_eq!(
                        full[((y + 1) * (w + 2) + x + 1) as usize],
                        source,
                        "{w}x{h} at {x},{y}"
                    );
                }
            }

            for handle in &handles {
                for rows in [1, 2, 3, 5, h + 2] {
                    let strips =
                        render_strips(handle, (w, h), rows, (0, w as i32 + 2));
                    let differs =
                        strips.iter().zip(&full).position(|(a, b)| a != b);

                    assert_eq!(
                        differs, None,
                        "{w}x{h}, {rows} rows per strip, {handle:?}"
                    );
                }

                // A window of columns shows the same pixels.
                let (x0, x1) = (3, 6);
                let window = render_strips(handle, (w, h), 2, (x0, x1));

                for (i, pixel) in window.iter().enumerate() {
                    let x = (i as u32 % (w + 2)) as i32;
                    let expected = if (x0..x1).contains(&x) {
                        full[i]
                    } else {
                        Rgb888::BLACK
                    };

                    assert_eq!(*pixel, expected, "{w}x{h}, pixel {i}");
                }
            }
        }
    }

    #[test]
    fn rejects_unknown_encodings() {
        let renderer = Renderer::<Rgb888>::new();
        let handle = Handle::from_bytes(Bytes::from_static(b"\x89PNG...."));

        assert!(renderer.load_image(&handle).is_err());
        assert_eq!(renderer.measure_image(&handle), None);
    }
}
