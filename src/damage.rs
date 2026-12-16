//! Damage tracking: fingerprints of display list items (ADR 0015).
use crate::color::{DisplayColor, Paint};
use crate::primitive::{Item, Polygon, Primitive};
use crate::raster::polygon::ONE;
use crate::text::Face;

use core::hash::{Hash, Hasher};
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
use embedded_graphics::primitives::Rectangle;

/// A 64-bit FNV-1a hasher: tiny, no dependencies, good enough to detect
/// changes between frames.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fnv(u64);

impl Fnv {
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// Mixes the fingerprint of an item into the hash of a strip. The result
/// depends on the order of the items, like the drawing does.
pub(crate) fn mix(hash: u64, fingerprint: u64) -> u64 {
    (hash ^ fingerprint)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15)
        .rotate_left(29)
}

/// The initial hash of every strip: depends on the background.
pub(crate) fn seed<C: DisplayColor>(background: C) -> u64 {
    let mut hasher = Fnv::new();
    color(&mut hasher, background);
    hasher.finish()
}

/// Returns a fingerprint of everything that affects the pixels drawn by an
/// item.
pub(crate) fn fingerprint<C: DisplayColor>(item: &Item<C>) -> u64 {
    let mut h = Fnv::new();

    rectangle(&mut h, &item.clip);

    match &item.primitive {
        Primitive::Quad(quad) => {
            h.write_u8(0);
            rectangle(&mut h, &quad.rect);
            quad.radii.hash(&mut h);
            paint(&mut h, quad.fill);
            quad.gradient.hash(&mut h);
            match quad.border {
                Some((width, border)) => {
                    h.write_u32(width);
                    paint(&mut h, Some(border));
                }
                None => h.write_u32(0),
            }
            h.write_u8(u8::from(quad.antialias));
        }
        Primitive::Text(run) => {
            h.write_u8(1);
            h.write(
                run.content[run.start as usize..run.end as usize].as_bytes(),
            );
            point(&mut h, run.origin);
            match run.face {
                Face::Gray(font) => (font as *const _ as usize).hash(&mut h),
                Face::Mono(font) => (font as *const _ as usize).hash(&mut h),
            }
            paint(&mut h, Some(run.paint));
            h.write_u8(
                u8::from(run.underline) | u8::from(run.strikethrough) << 1,
            );
        }
        Primitive::Polygon(polygon) => {
            h.write_u8(2);
            for p in polygon.points.iter() {
                point(&mut h, *p);
            }
            polygon.ends.hash(&mut h);
            h.write_u8(
                u8::from(polygon.even_odd) | u8::from(polygon.antialias) << 1,
            );
            paint(&mut h, Some(polygon.paint));
        }
        #[cfg(feature = "image")]
        Primitive::Image(image) => {
            h.write_u8(3);
            image.handle.id().hash(&mut h);
            rectangle(&mut h, &image.rect);
            h.write_u8(image.opacity);
        }
    }

    h.finish()
}

/// Fingerprints a polygon separately for each strip it touches.
///
/// A strip only depends on the edges that cross its rows (plus the paint,
/// the flags and the layer clip within the strip), so when a long shape such
/// as a gauge arc changes at one end, only the strips around that end change.
///
/// `strips` receives one fingerprint per strip from `first`; strip `s`
/// covers the pixel rows `top + s * rows ..` (clipped to `bottom`).
pub(crate) fn polygon_strips<C: DisplayColor>(
    polygon: &Polygon<C>,
    area: &Rectangle,
    rows: u32,
    first: usize,
    strips: &mut [u64],
) {
    let top = area.top_left.y;
    let bottom = top + area.size.height as i32;

    for (i, hash) in strips.iter_mut().enumerate() {
        let strip_top = top + ((first + i) as u32 * rows) as i32;
        let strip = Rectangle::new(
            Point::new(area.top_left.x, strip_top),
            embedded_graphics::geometry::Size::new(
                area.size.width,
                rows.min((bottom - strip_top) as u32),
            ),
        );

        let mut h = Fnv::new();
        h.write_u8(2);
        rectangle(&mut h, &polygon.layer_clip.intersection(&strip));
        h.write_u8(
            u8::from(polygon.even_odd) | u8::from(polygon.antialias) << 1,
        );
        paint(&mut h, Some(polygon.paint));
        *hash = h.finish();
    }

    let last = first + strips.len() - 1;
    let mut start = 0;

    for &end in polygon.ends.iter() {
        let contour = &polygon.points[start..end as usize];
        start = end as usize;

        for (j, &a) in contour.iter().enumerate() {
            let b = contour[(j + 1) % contour.len()];

            // Horizontal edges never cross a sample row.
            if a.y == b.y {
                continue;
            }

            // Pixel rows whose samples the edge can cross.
            let row0 = a.y.min(b.y).div_euclid(ONE);
            let row1 = (a.y.max(b.y) - 1).div_euclid(ONE);

            let strip_of =
                |row: i32| ((row.max(top) - top) as u32 / rows) as usize;
            let s0 = strip_of(row0).max(first);
            let s1 = strip_of(row1.min(bottom - 1)).min(last);

            if row1 < top || row0 >= bottom || s0 > s1 {
                continue;
            }

            let mut e = Fnv::new();
            point(&mut e, a);
            point(&mut e, b);
            let edge = e.finish();

            for hash in &mut strips[s0 - first..=s1 - first] {
                *hash = mix(*hash, edge);
            }
        }
    }
}

fn color<C: DisplayColor>(h: &mut Fnv, color: C) {
    let rgb: Rgb888 = color.into();
    h.write(&[rgb.r(), rgb.g(), rgb.b()]);
}

fn paint<C: DisplayColor>(h: &mut Fnv, paint: Option<Paint<C>>) {
    match paint {
        Some(paint) => {
            color(h, paint.color);
            h.write_u8(paint.alpha);
        }
        None => h.write_u16(0xffff),
    }
}

fn point(h: &mut Fnv, p: Point) {
    h.write_i32(p.x);
    h.write_i32(p.y);
}

fn rectangle(h: &mut Fnv, r: &Rectangle) {
    point(h, r.top_left);
    h.write_u32(r.size.width);
    h.write_u32(r.size.height);
}
