//! Anti-aliased bitmap fonts in the EGF format (ADR 0014).
//!
//! Glyphs are pre-rendered at a fixed pixel size with 4 bits of coverage per
//! pixel by `tools/fontgen`, and read straight from flash.
use core::fmt;

const HEADER: usize = 16;
const RECORD: usize = 16;

/// A proportional font with anti-aliased (4-bit) glyphs, in the EGF format
/// produced by `tools/fontgen`.
///
/// ```rust,ignore
/// static MY_FONT: GrayFont = GrayFont::new(include_bytes!("my-font-16.egf"));
/// ```
#[derive(Clone, Copy)]
pub struct GrayFont {
    data: &'static [u8],
    size: u16,
    ascent: u16,
    descent: u16,
    count: u16,
    fallback: Option<Glyph>,
}

/// The metrics and bitmap location of a glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Glyph {
    pub width: u8,
    pub height: u8,
    pub left: i8,
    pub top: i8,
    pub advance: u8,
    pub offset: u32,
}

const fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

const fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]])
}

impl GrayFont {
    /// Loads an EGF font. In a `static`, invalid data fails to compile.
    ///
    /// # Panics
    /// If `data` is not a valid EGF font.
    pub const fn new(data: &'static [u8]) -> Self {
        assert!(data.len() >= HEADER, "EGF: too short");
        assert!(
            data[0] == b'E'
                && data[1] == b'G'
                && data[2] == b'F'
                && data[3] == b'1',
            "EGF: bad magic"
        );
        assert!(data[12] == 4, "EGF: only 4 bits per pixel are supported");

        let count = u16_at(data, 10);
        assert!(
            data.len() >= HEADER + count as usize * RECORD,
            "EGF: truncated glyph table"
        );

        let mut font = Self {
            data,
            size: u16_at(data, 4),
            ascent: u16_at(data, 6),
            descent: u16_at(data, 8),
            count,
            fallback: None,
        };

        font.fallback = font.find('?');
        font
    }

    /// The pixel size the font was rendered at.
    pub const fn size(&self) -> u16 {
        self.size
    }

    /// Pixels above the baseline.
    pub const fn ascent(&self) -> u16 {
        self.ascent
    }

    /// Pixels below the baseline.
    pub const fn descent(&self) -> u16 {
        self.descent
    }

    /// The height of a line of glyphs: ascent plus descent.
    pub const fn height(&self) -> u16 {
        self.ascent + self.descent
    }

    const fn record(&self, index: usize) -> (u32, Glyph) {
        let at = HEADER + index * RECORD;
        let d = self.data;

        (
            u32_at(d, at),
            Glyph {
                offset: u32_at(d, at + 4),
                width: d[at + 8],
                height: d[at + 9],
                left: d[at + 10] as i8,
                top: d[at + 11] as i8,
                advance: d[at + 12],
            },
        )
    }

    const fn find(&self, c: char) -> Option<Glyph> {
        let target = c as u32;
        let (mut low, mut high) = (0, self.count as usize);

        while low < high {
            let middle = (low + high) / 2;
            // Only the code is read while searching.
            let code = u32_at(self.data, HEADER + middle * RECORD);

            if code == target {
                return Some(self.record(middle).1);
            } else if code < target {
                low = middle + 1;
            } else {
                high = middle;
            }
        }

        None
    }

    /// Returns the glyph of `c`, or of `?` if the font does not have it.
    pub(crate) fn glyph(&self, c: char) -> Glyph {
        self.find(c).or(self.fallback).unwrap_or(Glyph {
            width: 0,
            height: 0,
            left: 0,
            top: 0,
            advance: 0,
            offset: 0,
        })
    }

    /// The 4-bit coverage of a glyph: rows of `width.div_ceil(2)` bytes.
    pub(crate) fn bitmap(&self, glyph: &Glyph) -> &'static [u8] {
        let start =
            HEADER + self.count as usize * RECORD + glyph.offset as usize;
        let len =
            usize::from(glyph.width).div_ceil(2) * usize::from(glyph.height);

        self.data.get(start..start + len).unwrap_or(&[])
    }
}

impl fmt::Debug for GrayFont {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GrayFont")
            .field("size", &self.size)
            .field("glyphs", &self.count)
            .finish_non_exhaustive()
    }
}

/// The anti-aliased fonts bundled with the crate: Fira Sans (SIL Open Font
/// License 1.1), Latin-1 plus common typographic characters.
///
/// Only the fonts you reference are linked into your binary.
pub mod fira_sans {
    use super::GrayFont;

    macro_rules! fonts {
        ($($name:ident => $file:literal),* $(,)?) => {
            $(
                #[doc = concat!("Fira Sans, `", $file, "`.")]
                pub static $name: GrayFont =
                    GrayFont::new(include_bytes!(concat!("fonts/", $file)));
            )*
        };
    }

    fonts! {
        REGULAR_10 => "fira-sans-10.egf",
        REGULAR_12 => "fira-sans-12.egf",
        REGULAR_14 => "fira-sans-14.egf",
        REGULAR_16 => "fira-sans-16.egf",
        REGULAR_18 => "fira-sans-18.egf",
        REGULAR_20 => "fira-sans-20.egf",
        REGULAR_24 => "fira-sans-24.egf",
        REGULAR_32 => "fira-sans-32.egf",
        BOLD_12 => "fira-sans-bold-12.egf",
        BOLD_14 => "fira-sans-bold-14.egf",
        BOLD_16 => "fira-sans-bold-16.egf",
        BOLD_20 => "fira-sans-bold-20.egf",
        BOLD_24 => "fira-sans-bold-24.egf",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_have_latin_1() {
        let font = &fira_sans::REGULAR_16;

        assert_eq!(font.size(), 16);
        assert!(font.ascent() > 10 && font.descent() > 2);

        let a = font.glyph('a');
        assert!(a.width > 0 && a.advance > 0);
        assert_ne!(font.glyph('é'), font.glyph('?'));
        assert_ne!(font.glyph('°'), font.glyph('?'));
        assert_eq!(font.glyph('\u{4E2D}'), font.glyph('?'));

        let bitmap = font.bitmap(&a);
        assert_eq!(
            bitmap.len(),
            usize::from(a.width).div_ceil(2) * usize::from(a.height)
        );
        assert!(bitmap.iter().any(|b| *b != 0));
    }

    #[test]
    fn proportional_advances() {
        let font = &fira_sans::REGULAR_16;

        assert!(font.glyph('i').advance < font.glyph('W').advance);
    }
}
