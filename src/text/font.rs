//! Mapping iced fonts to `embedded-graphics` monospaced fonts.
use embedded_graphics::mono_font::MonoFont;
use embedded_graphics::mono_font::iso_8859_1 as fonts;
use iced_core::Pixels;
use iced_core::font::{self, Font};

/// Chooses the [`MonoFont`] used to draw an iced [`Font`] at a given size.
///
/// This is an associated function, not a method, because iced creates
/// paragraphs without access to the renderer
/// ([`Paragraph::with_text`](iced_core::text::Paragraph::with_text)), and the
/// fork has no safe global state (ADR 0006). Implement it on your own type to
/// use custom fonts, and pass that type as the second parameter of
/// [`Renderer`](crate::Renderer).
///
/// Monospaced fonts do not scale: the provider picks the closest bitmap size.
pub trait FontProvider: 'static {
    /// Returns the [`MonoFont`] for the given [`Font`] and text size.
    fn resolve(font: Font, size: Pixels) -> &'static MonoFont<'static>;
}

/// The default [`FontProvider`]: the ISO 8859-1 (Latin-1) fonts bundled with
/// `embedded-graphics`.
///
/// It picks the tallest font whose glyphs fit in the text size (from 4×6 up
/// to 10×20), and the bold or italic variant when the [`Font`] asks for it and
/// one exists at that size. Font families are ignored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DefaultFonts;

impl FontProvider for DefaultFonts {
    fn resolve(font: Font, size: Pixels) -> &'static MonoFont<'static> {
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
            &fonts::FONT_4X6
        } else if size < 8.0 {
            &fonts::FONT_5X7
        } else if size < 9.0 {
            &fonts::FONT_5X8
        } else if size < 10.0 {
            &fonts::FONT_6X9
        } else if size < 12.0 {
            &fonts::FONT_6X10
        } else if size < 13.0 {
            &fonts::FONT_6X12
        } else if size < 14.0 {
            match (bold, italic) {
                (true, _) => &fonts::FONT_7X13_BOLD,
                (false, true) => &fonts::FONT_7X13_ITALIC,
                (false, false) => &fonts::FONT_7X13,
            }
        } else if size < 15.0 {
            if bold {
                &fonts::FONT_7X14_BOLD
            } else {
                &fonts::FONT_7X14
            }
        } else if size < 18.0 {
            if bold {
                &fonts::FONT_9X15_BOLD
            } else {
                &fonts::FONT_9X15
            }
        } else if size < 20.0 {
            if bold {
                &fonts::FONT_9X18_BOLD
            } else {
                &fonts::FONT_9X18
            }
        } else {
            &fonts::FONT_10X20
        }
    }
}

/// The horizontal advance of every glyph of a [`MonoFont`], in pixels.
pub(crate) fn advance(font: &MonoFont<'_>) -> u32 {
    font.character_size.width + font.character_spacing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_pick_fitting_fonts() {
        let f = |size| DefaultFonts::resolve(Font::DEFAULT, Pixels(size));

        assert_eq!(f(16.0).character_size.height, 15);
        assert_eq!(f(13.0).character_size.height, 13);
        assert_eq!(f(30.0).character_size.height, 20);
        assert_eq!(f(1.0).character_size.height, 6);
    }
}
