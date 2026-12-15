//! Generates the anti-aliased bitmap fonts bundled with
//! `iced_embedded_graphics` (ADR 0014).
//!
//! ```sh
//! cargo run -p fontgen
//! ```
//!
//! Each font is rasterized with `fontdue` at a fixed pixel size into an
//! EGF file (`src/text/fonts/<name>-<size>.egf`):
//!
//! ```text
//! header (16 bytes, little endian)
//!   0  magic          b"EGF1"
//!   4  size           u16  pixel size the font was rasterized at
//!   6  ascent         u16  pixels above the baseline
//!   8  descent        u16  pixels below the baseline
//!  10  glyph count    u16
//!  12  bits per pixel u8   always 4
//!  13  reserved       [u8; 3]
//! glyphs (16 bytes each, sorted by code point)
//!   0  code point     u32
//!   4  bitmap offset  u32  from the start of the bitmap section
//!   8  width          u8
//!   9  height         u8
//!  10  left           i8   from the pen position to the bitmap
//!  11  top            i8   from the baseline up to the first row
//!  12  advance        u8   pen advance, in whole pixels
//!  13  reserved       [u8; 3]
//! bitmaps
//!   4 bits per pixel, high nibble first, rows padded to whole bytes
//! ```
use fontdue::{Font, FontSettings};

use std::path::PathBuf;

/// Typefaces and the pixel sizes generated for each.
const FONTS: &[(&str, &str, &[u16])] = &[
    (
        "FiraSans-Regular.ttf",
        "fira-sans",
        &[10, 12, 14, 16, 18, 20, 24, 32],
    ),
    ("FiraSans-Bold.ttf", "fira-sans-bold", &[12, 14, 16, 20, 24]),
];

/// Latin-1 plus common typographic characters.
fn charset() -> impl Iterator<Item = char> {
    (' '..='~')
        .chain('\u{A0}'..='\u{FF}')
        .chain(['–', '—', '‘', '’', '“', '”', '•', '…', '€', '−'])
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output = root.join("../../src/text/fonts");

    for (file, name, sizes) in FONTS {
        let data = std::fs::read(root.join("fonts").join(file))
            .unwrap_or_else(|error| panic!("{file}: {error}"));
        let font = Font::from_bytes(data, FontSettings::default())
            .unwrap_or_else(|error| panic!("{file}: {error}"));

        for &size in *sizes {
            let bytes = generate(&font, size);
            let path = output.join(format!("{name}-{size}.egf"));

            std::fs::write(&path, &bytes).unwrap();
            println!("{} ({} bytes)", path.display(), bytes.len());
        }
    }
}

fn generate(font: &Font, size: u16) -> Vec<u8> {
    let px = f32::from(size);
    let line = font
        .horizontal_line_metrics(px)
        .expect("horizontal metrics");
    let ascent = line.ascent.ceil() as u16;
    let descent = (-line.descent).ceil() as u16;

    let mut chars: Vec<char> = charset()
        .filter(|c| *c == ' ' || font.lookup_glyph_index(*c) != 0)
        .collect();
    chars.sort_unstable();
    chars.dedup();

    let mut records = Vec::new();
    let mut bitmaps = Vec::new();

    for c in &chars {
        let (metrics, coverage) = font.rasterize(*c, px);
        let width = u8::try_from(metrics.width).expect("glyph too wide");
        let height = u8::try_from(metrics.height).expect("glyph too tall");
        let top = metrics.ymin + metrics.height as i32;
        let offset = bitmaps.len() as u32;

        for row in coverage.chunks(metrics.width.max(1)).take(metrics.height) {
            for pair in row.chunks(2) {
                let nibble = |value: u8| (u16::from(value) * 15 + 127) / 255;
                let high = nibble(pair[0]);
                let low = pair.get(1).copied().map_or(0, nibble);

                bitmaps.push((high << 4 | low) as u8);
            }
        }

        records.extend_from_slice(&u32::from(*c).to_le_bytes());
        records.extend_from_slice(&offset.to_le_bytes());
        records.push(width);
        records.push(height);
        records.push(i8::try_from(metrics.xmin).unwrap() as u8);
        records.push(i8::try_from(top).unwrap() as u8);
        records.push(metrics.advance_width.round() as u8);
        records.extend_from_slice(&[0; 3]);
    }

    let mut bytes = Vec::with_capacity(16 + records.len() + bitmaps.len());
    bytes.extend_from_slice(b"EGF1");
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&ascent.to_le_bytes());
    bytes.extend_from_slice(&descent.to_le_bytes());
    bytes.extend_from_slice(&(chars.len() as u16).to_le_bytes());
    bytes.push(4);
    bytes.extend_from_slice(&[0; 3]);
    bytes.extend_from_slice(&records);
    bytes.extend_from_slice(&bitmaps);
    bytes
}
