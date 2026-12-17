//! Damage tracking: fingerprints of display list items (ADR 0015).
use crate::color::{DisplayColor, Paint};
use crate::primitive::{Item, Polygon, Primitive};
use crate::raster::polygon::ONE;
use crate::text::Face;

use alloc::vec::Vec;
use core::hash::{Hash, Hasher};
use embedded_graphics::geometry::Point;
use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
use embedded_graphics::primitives::Rectangle;

/// A small 64-bit hasher, good enough to detect changes between frames.
///
/// It mixes up to 8 bytes with one multiplication (a 64-bit multiplication
/// is expensive on 32-bit targets), so an integer or a point costs one or
/// two, not one per byte.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fingerprint(u64);

impl Fingerprint {
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn word(&mut self, word: u64) {
        self.0 = mix(self.0, word);
    }
}

impl Hasher for Fingerprint {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();

        for word in words {
            self.word(u64::from_le_bytes(*word));
        }

        if !rest.is_empty() {
            // The length goes in the byte that the rest never reaches, so
            // trailing zeros count.
            let mut word = [0; 8];
            word[..rest.len()].copy_from_slice(rest);
            word[7] = rest.len() as u8;
            self.word(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.word(u64::from(value) | 1 << 56);
    }

    fn write_u32(&mut self, value: u32) {
        self.word(u64::from(value) | 4 << 56);
    }

    fn write_i32(&mut self, value: i32) {
        self.write_u32(value as u32);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// The most pieces kept for a strip. A strip with more is redrawn across
/// its whole width when it changes.
pub(crate) const MAX_PIECES: usize = 64;

/// A part of what a strip shows: an item, or one edge of a polygon, and the
/// columns `[x0, x1)` where it can change pixels (ADR 0027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Piece {
    pub hash: u64,
    pub x0: i32,
    pub x1: i32,
}

/// The pieces of a strip, sorted by hash once complete.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Pieces {
    list: Vec<Piece>,
    /// Too many pieces: the changed columns are unknown.
    overflow: bool,
}

impl Pieces {
    pub fn clear(&mut self) {
        self.list.clear();
        self.overflow = false;
    }

    pub fn push(&mut self, piece: Piece) {
        if self.overflow {
            return;
        }

        if self.list.len() == MAX_PIECES {
            self.overflow = true;
            self.list.clear();
            return;
        }

        self.list.push(piece);
    }

    /// Sorts the pieces, so they can be compared with [`changed_columns`].
    pub fn finish(&mut self) {
        self.list.sort_unstable_by_key(|piece| piece.hash);
    }
}

/// Returns the columns `[x0, x1)` that can differ between two versions of a
/// strip, from the pieces that are in one and not in the other.
///
/// Returns `None` when they are unknown (too many pieces), or when the
/// pieces are the same and only their order changed: then the whole strip
/// must be redrawn.
pub(crate) fn changed_columns(
    old: &Pieces,
    new: &Pieces,
) -> Option<(i32, i32)> {
    if old.overflow || new.overflow {
        return None;
    }

    let (mut x0, mut x1) = (i32::MAX, i32::MIN);
    let mut changed = |piece: &Piece| {
        x0 = x0.min(piece.x0);
        x1 = x1.max(piece.x1);
    };

    let (mut i, mut j) = (0, 0);
    let (a, b) = (&old.list, &new.list);

    while i < a.len() && j < b.len() {
        if a[i].hash == b[j].hash {
            i += 1;
            j += 1;
        } else if a[i].hash < b[j].hash {
            changed(&a[i]);
            i += 1;
        } else {
            changed(&b[j]);
            j += 1;
        }
    }

    a[i..].iter().chain(&b[j..]).for_each(&mut changed);

    (x0 < x1).then_some((x0, x1))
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
    let mut hasher = Fingerprint::new();
    color(&mut hasher, background);
    hasher.finish()
}

/// Returns a fingerprint of everything that affects the pixels drawn by an
/// item.
pub(crate) fn fingerprint<C: DisplayColor>(item: &Item<C>) -> u64 {
    let mut h = Fingerprint::new();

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
/// covers the pixel rows `top + s * rows ..` (clipped to `bottom`). Each
/// edge is also added to the [`Pieces`] of the strips it crosses, with the
/// columns it spans.
pub(crate) fn polygon_strips<C: DisplayColor>(
    polygon: &Polygon<C>,
    area: &Rectangle,
    rows: u32,
    first: usize,
    strips: &mut [u64],
    pieces: &mut [Pieces],
) {
    // What every edge piece depends on besides its own vertices.
    let header = {
        let mut h = Fingerprint::new();
        rectangle(&mut h, &polygon.layer_clip);
        h.write_u8(
            u8::from(polygon.even_odd) | u8::from(polygon.antialias) << 1,
        );
        paint(&mut h, Some(polygon.paint));
        h.finish()
    };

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

        let mut h = Fingerprint::new();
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

            let mut e = Fingerprint::new();
            point(&mut e, a);
            point(&mut e, b);
            let edge = e.finish();

            for hash in &mut strips[s0 - first..=s1 - first] {
                *hash = mix(*hash, edge);
            }

            // Anti-aliasing reaches the pixel on each side of a crossing.
            let piece = Piece {
                hash: mix(edge, header),
                x0: a.x.min(b.x).div_euclid(ONE) - 1,
                x1: a.x.max(b.x).div_euclid(ONE) + 2,
            };

            for strip in &mut pieces[s0 - first..=s1 - first] {
                strip.push(piece);
            }
        }
    }
}

fn color<C: DisplayColor>(h: &mut Fingerprint, color: C) {
    let rgb: Rgb888 = color.into();
    h.write(&[rgb.r(), rgb.g(), rgb.b()]);
}

fn paint<C: DisplayColor>(h: &mut Fingerprint, paint: Option<Paint<C>>) {
    match paint {
        Some(paint) => {
            color(h, paint.color);
            h.write_u8(paint.alpha);
        }
        None => h.write_u16(0xffff),
    }
}

fn point(h: &mut Fingerprint, p: Point) {
    h.word(u64::from(p.x as u32) | u64::from(p.y as u32) << 32);
}

fn rectangle(h: &mut Fingerprint, r: &Rectangle) {
    point(h, r.top_left);
    h.write_u32(r.size.width);
    h.write_u32(r.size.height);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(parts: &[&[u8]]) -> u64 {
        let mut h = Fingerprint::new();

        for part in parts {
            h.write(part);
        }

        h.finish()
    }

    #[test]
    fn fingerprints_tell_bytes_apart() {
        let long = b"the quick brown fox";

        assert_eq!(hash(&[long]), hash(&[long]));
        assert_ne!(hash(&[long]), hash(&[b"the quick brown fix"]));
        assert_ne!(hash(&[long]), hash(&[b"the quick brown fo"]));
        // Trailing zeros and the order count.
        assert_ne!(hash(&[&[1]]), hash(&[&[1, 0]]));
        assert_ne!(hash(&[&[0; 8]]), hash(&[&[0; 9]]));
        assert_ne!(hash(&[&[1], &[2]]), hash(&[&[2], &[1]]));

        let mut a = Fingerprint::new();
        point(&mut a, Point::new(1, 2));
        let mut b = Fingerprint::new();
        point(&mut b, Point::new(2, 1));
        assert_ne!(a.finish(), b.finish());
    }
}
