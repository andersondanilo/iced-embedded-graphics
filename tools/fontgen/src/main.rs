//! Generates the anti-aliased bitmap fonts bundled with
//! `iced_embedded_graphics` (ADR 0014), or fonts for an application.
//!
//! ```sh
//! # The bundled Fira Sans sizes, into src/text/fonts:
//! cargo run -p fontgen
//!
//! # A font of an application, with only the characters it shows:
//! cargo run -p fontgen -- --font MyFont.ttf --size 48 \
//!     --chars "0123456789:.°-" --out clock-48.egf
//! ```
//!
//! Only the characters an application shows need to be in its fonts: a
//! 48 px font of the digits for a big clock is a few kilobytes, a whole
//! Latin-1 font of that size several tens. `--chars` takes the characters,
//! `--charset` a named set (`ascii`, `latin1`, the default, or `digits`);
//! both may be given. The space and `?` (shown for missing characters) are
//! always included.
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

/// The named character sets of `--charset`.
fn named_charset(name: &str) -> Vec<char> {
    match name {
        "latin1" => charset().collect(),
        "ascii" => (' '..='~').collect(),
        "digits" => "0123456789.,:-+%°".chars().collect(),
        _ => usage(&format!("unknown charset {name}")),
    }
}

fn usage(error: &str) -> ! {
    eprintln!("error: {error}");
    eprintln!(
        "usage: fontgen [--font <ttf> --size <px> --out <egf> \
         [--chars <text>] [--charset ascii|latin1|digits]]"
    );
    std::process::exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        bundled();
    } else {
        custom(&args);
    }
}

/// Generates one font from the command line options.
fn custom(args: &[String]) {
    let mut font = None;
    let mut size = None;
    let mut out = None;
    let mut chars: Vec<char> = Vec::new();
    let mut named = false;
    let mut args = args.iter();

    while let Some(option) = args.next() {
        let mut value = || {
            args.next()
                .unwrap_or_else(|| usage(&format!("{option} expects a value")))
        };

        match option.as_str() {
            "--font" => font = Some(PathBuf::from(value())),
            "--size" => {
                size = Some(value().parse::<u16>().unwrap_or_else(|_| {
                    usage("--size expects a size in pixels")
                }));
            }
            "--out" => out = Some(PathBuf::from(value())),
            "--chars" => chars.extend(value().chars()),
            "--charset" => {
                chars.extend(named_charset(value()));
                named = true;
            }
            _ => usage(&format!("unknown option {option}")),
        }
    }

    let font_path = font.unwrap_or_else(|| usage("--font is required"));
    let size = size.unwrap_or_else(|| usage("--size is required"));
    let out = out.unwrap_or_else(|| usage("--out is required"));

    if chars.is_empty() && !named {
        chars = charset().collect();
    }

    chars.extend([' ', '?']);

    let font = load(&font_path);
    let missing: String = chars
        .iter()
        .filter(|c| **c != ' ' && font.lookup_glyph_index(**c) == 0)
        .collect();

    if !missing.is_empty() {
        eprintln!("warning: the font has no glyph for {missing:?}");
    }

    let bytes = generate(&font, size, chars);
    std::fs::write(&out, &bytes)
        .unwrap_or_else(|error| panic!("{}: {error}", out.display()));
    println!("{} ({} bytes)", out.display(), bytes.len());
}

fn load(path: &std::path::Path) -> Font {
    let data = std::fs::read(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));

    Font::from_bytes(data, FontSettings::default())
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Regenerates the bundled fonts.
fn bundled() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output = root.join("../../src/text/fonts");

    for (file, name, sizes) in FONTS {
        let font = load(&root.join("fonts").join(file));

        for &size in *sizes {
            let bytes = generate(&font, size, charset());
            let path = output.join(format!("{name}-{size}.egf"));

            std::fs::write(&path, &bytes).unwrap();
            println!("{} ({} bytes)", path.display(), bytes.len());
        }
    }
}

/// Rasterizes the glyphs of `chars` that the font has at `size` pixels
/// into an EGF file.
fn generate(
    font: &Font,
    size: u16,
    chars: impl IntoIterator<Item = char>,
) -> Vec<u8> {
    let px = f32::from(size);
    let line = font
        .horizontal_line_metrics(px)
        .expect("horizontal metrics");
    let ascent = line.ascent.ceil() as u16;
    let descent = (-line.descent).ceil() as u16;

    let mut chars: Vec<char> = chars
        .into_iter()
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
