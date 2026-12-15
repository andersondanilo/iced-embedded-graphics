//! Mapping iced fonts to bitmap fonts.
use crate::text::gray::{GrayFont, fira_sans};

use core::fmt;
use embedded_graphics::mono_font::MonoFont;
use embedded_graphics::mono_font::iso_8859_1 as mono;
use iced_core::Pixels;
use iced_core::font::{self, Font};

/// A bitmap font the renderer can draw: an anti-aliased, proportional
/// [`GrayFont`] or an `embedded-graphics` [`MonoFont`].
#[derive(Clone, Copy)]
pub enum Face {
    /// An anti-aliased, proportional font (ADR 0014).
    Gray(&'static GrayFont),
    /// A 1-bit monospaced `embedded-graphics` font.
    Mono(&'static MonoFont<'static>),
}

impl Face {
    /// The horizontal advance of `c`, in pixels.
    pub(crate) fn advance(self, c: char) -> u32 {
        match self {
            Face::Gray(font) => u32::from(font.glyph(c).advance),
            Face::Mono(font) => {
                font.character_size.width + font.character_spacing
            }
        }
    }

    /// The width of a string, in pixels.
    pub(crate) fn width(self, text: &str) -> u32 {
        match self {
            Face::Gray(font) => {
                text.chars().map(|c| u32::from(font.glyph(c).advance)).sum()
            }
            Face::Mono(_) => text.chars().count() as u32 * self.advance(' '),
        }
    }

    /// The height of the glyph box (ascent and descent), in pixels.
    pub(crate) fn height(self) -> u32 {
        match self {
            Face::Gray(font) => u32::from(font.height()),
            Face::Mono(font) => font.character_size.height,
        }
    }
}

impl From<&'static GrayFont> for Face {
    fn from(font: &'static GrayFont) -> Self {
        Face::Gray(font)
    }
}

impl From<&'static MonoFont<'static>> for Face {
    fn from(font: &'static MonoFont<'static>) -> Self {
        Face::Mono(font)
    }
}

impl fmt::Debug for Face {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Face::Gray(font) => f.debug_tuple("Gray").field(font).finish(),
            Face::Mono(font) => {
                f.debug_tuple("Mono").field(&font.character_size).finish()
            }
        }
    }
}

/// Chooses the [`Face`] used to draw an iced [`Font`] at a given size.
///
/// This is an associated function, not a method, because iced creates
/// paragraphs without access to the renderer
/// ([`Paragraph::with_text`](iced_core::text::Paragraph::with_text)), and the
/// fork has no safe global state (ADR 0006). Implement it on your own type to
/// use other fonts or sizes, and pass that type as the second parameter of
/// [`Renderer`](crate::Renderer).
///
/// Bitmap fonts do not scale: pick the closest size you have.
pub trait FontProvider: 'static {
    /// Returns the [`Face`] for the given [`Font`] and text size.
    fn resolve(font: Font, size: Pixels) -> Face;
}

/// The default [`FontProvider`].
///
/// - Every family except [`Family::Monospace`](font::Family::Monospace) uses
///   anti-aliased **Fira Sans** at the closest bundled size: regular 12, 14,
///   16, 20 and 24 px, and bold (semibold and heavier) 14, 16 and 20 px.
/// - [`Font::MONOSPACE`] uses the ISO 8859-1 [`MonoFont`]s of
///   `embedded-graphics`, the tallest whose glyphs fit the size.
///
/// Other bundled sizes (see [`fira_sans`](crate::fonts::fira_sans)) are only
/// linked if a custom [`FontProvider`] uses them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DefaultFonts;

impl FontProvider for DefaultFonts {
    fn resolve(font: Font, size: Pixels) -> Face {
        if font.family == font::Family::Monospace {
            return Face::Mono(monospace(font, size));
        }

        let bold = matches!(
            font.weight,
            font::Weight::Semibold
                | font::Weight::Bold
                | font::Weight::ExtraBold
                | font::Weight::Black
        );

        let fonts: &[&'static GrayFont] = if bold {
            &[
                &fira_sans::BOLD_14,
                &fira_sans::BOLD_16,
                &fira_sans::BOLD_20,
            ]
        } else {
            &[
                &fira_sans::REGULAR_12,
                &fira_sans::REGULAR_14,
                &fira_sans::REGULAR_16,
                &fira_sans::REGULAR_20,
                &fira_sans::REGULAR_24,
            ]
        };

        Face::Gray(closest(fonts, size))
    }
}

/// Returns the font whose size is closest to `size` (the smaller on ties).
pub fn closest(fonts: &[&'static GrayFont], size: Pixels) -> &'static GrayFont {
    let mut best = fonts[0];

    for font in fonts {
        let distance = libm::fabsf(f32::from(font.size()) - size.0);

        if distance < libm::fabsf(f32::from(best.size()) - size.0) {
            best = font;
        }
    }

    best
}

/// The tallest ISO 8859-1 [`MonoFont`] that fits `size`, with bold or italic
/// variants when available.
fn monospace(font: Font, size: Pixels) -> &'static MonoFont<'static> {
    let bold = matches!(
        font.weight,
        font::Weight::Semibold
            | font::Weight::Bold
            | font::Weight::ExtraBold
            | font::Weight::Black
    );
    let italic = font.style != font::Style::Normal;
    let size = size.0;

    if size < 7.0 {
        &mono::FONT_4X6
    } else if size < 8.0 {
        &mono::FONT_5X7
    } else if size < 9.0 {
        &mono::FONT_5X8
    } else if size < 10.0 {
        &mono::FONT_6X9
    } else if size < 12.0 {
        &mono::FONT_6X10
    } else if size < 13.0 {
        &mono::FONT_6X12
    } else if size < 14.0 {
        match (bold, italic) {
            (true, _) => &mono::FONT_7X13_BOLD,
            (false, true) => &mono::FONT_7X13_ITALIC,
            (false, false) => &mono::FONT_7X13,
        }
    } else if size < 15.0 {
        if bold {
            &mono::FONT_7X14_BOLD
        } else {
            &mono::FONT_7X14
        }
    } else if size < 18.0 {
        if bold {
            &mono::FONT_9X15_BOLD
        } else {
            &mono::FONT_9X15
        }
    } else if size < 20.0 {
        if bold {
            &mono::FONT_9X18_BOLD
        } else {
            &mono::FONT_9X18
        }
    } else {
        &mono::FONT_10X20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monospace_sizes_pick_fitting_fonts() {
        let f = |size| monospace(Font::MONOSPACE, Pixels(size));

        assert_eq!(f(16.0).character_size.height, 15);
        assert_eq!(f(13.0).character_size.height, 13);
        assert_eq!(f(30.0).character_size.height, 20);
        assert_eq!(f(1.0).character_size.height, 6);
    }

    #[test]
    fn default_text_is_antialiased_fira_sans() {
        let size = |font, px| match DefaultFonts::resolve(font, Pixels(px)) {
            Face::Gray(font) => font.size(),
            Face::Mono(_) => 0,
        };

        assert_eq!(size(Font::DEFAULT, 16.0), 16);
        assert_eq!(size(Font::DEFAULT, 17.0), 16);
        assert_eq!(size(Font::DEFAULT, 18.0), 16);
        assert_eq!(size(Font::DEFAULT, 19.0), 20);
        assert_eq!(size(Font::DEFAULT, 40.0), 24);
        assert_eq!(size(Font::DEFAULT, 8.0), 12);

        let bold = Font {
            weight: font::Weight::Bold,
            ..Font::DEFAULT
        };
        assert_eq!(size(bold, 16.0), 16);
        assert!(matches!(
            DefaultFonts::resolve(Font::MONOSPACE, Pixels(16.0)),
            Face::Mono(_)
        ));
    }
}
