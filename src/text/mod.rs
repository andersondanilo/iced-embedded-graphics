//! Text: monospaced fonts, paragraph layout and the iced text renderer.
mod font;
mod paragraph;

pub(crate) mod icons;

pub use font::{DefaultFonts, FontProvider};
pub use paragraph::Paragraph;

use crate::color::{DisplayColor, Paint};
use crate::convert;
use crate::primitive::{Primitive, Quad, TextRun};
use crate::raster::polygon::{self, ONE};
use crate::renderer::Renderer;
use icons::IconKind;

use alloc::string::String;
use embedded_graphics::geometry::{Point, Size};
use embedded_graphics::primitives::Rectangle;
use iced_core::text::{self, Alignment, Paragraph as _};
use iced_core::{Background, Color, Font, Pixels, alignment};

/// The font used for the built-in icons (checkmarks, arrows...).
///
/// Its characters are drawn as small vector shapes instead of glyphs
/// (ADR 0007).
pub const ICON_FONT: Font = Font::with_name("iced-embedded-graphics-icons");

/// Private use code points of the built-in icons.
pub(crate) mod icon {
    pub const CHECKMARK: char = '\u{F00C}';
    pub const ARROW_DOWN: char = '\u{F0D7}';
    pub const SCROLL_UP: char = '\u{F0D8}';
    pub const SCROLL_DOWN: char = '\u{F0DD}';
    pub const SCROLL_LEFT: char = '\u{F0D9}';
    pub const SCROLL_RIGHT: char = '\u{F0DA}';
    pub const ICED_LOGO: char = '\u{F0E7}';
}

impl<C: DisplayColor, F: FontProvider> text::Renderer for Renderer<C, F> {
    type Font = Font;
    type Paragraph = Paragraph<F>;
    type Editor = ();

    const ICON_FONT: Font = ICON_FONT;
    const CHECKMARK_ICON: char = icon::CHECKMARK;
    const ARROW_DOWN_ICON: char = icon::ARROW_DOWN;
    const SCROLL_UP_ICON: char = icon::SCROLL_UP;
    const SCROLL_DOWN_ICON: char = icon::SCROLL_DOWN;
    const SCROLL_LEFT_ICON: char = icon::SCROLL_LEFT;
    const SCROLL_RIGHT_ICON: char = icon::SCROLL_RIGHT;
    const ICED_LOGO: char = icon::ICED_LOGO;

    fn default_font(&self) -> Font {
        self.default_font
    }

    fn default_size(&self) -> Pixels {
        self.default_size
    }

    fn fill_paragraph(
        &mut self,
        paragraph: &Paragraph<F>,
        position: iced_core::Point,
        color: Color,
        clip_bounds: iced_core::Rectangle,
    ) {
        let transformation = self.transformation();
        let origin = position * transformation;
        let clip = convert::rectangle(clip_bounds * transformation);
        let mono = paragraph.mono();
        let advance = font::advance(mono) as i32;
        let glyph_height = mono.character_size.height;
        let line_px = paragraph.line_px();
        let glyph_offset = (line_px - glyph_height as f32) / 2.0;
        let content = paragraph.shared_content();
        let default_paint = Paint::new(color);

        for (row, line) in paragraph.lines().iter().enumerate() {
            let x = convert::coord(origin.x + line.x);
            let y = convert::coord(origin.y + row as f32 * line_px);
            let glyph_y =
                convert::coord(origin.y + row as f32 * line_px + glyph_offset);

            if paragraph.spans().is_empty() {
                if let Some(paint) = default_paint {
                    self.push_run(
                        content, line.start, line.end, x, glyph_y, mono, paint,
                        false, false, clip,
                    );
                }
                continue;
            }

            for span in paragraph.spans() {
                let start = span.start.max(line.start);
                let end = span.end.min(line.end);

                if start >= end {
                    continue;
                }

                let before = content[line.start..start].chars().count() as i32;
                let count = content[start..end].chars().count() as u32;
                let span_x = x + before * advance;

                if let Some(highlight) = span.highlight {
                    let fill = Paint::new(match highlight.background {
                        Background::Color(color) => color,
                        Background::Gradient(_) => Color::TRANSPARENT,
                    });
                    let rect = Rectangle::new(
                        Point::new(span_x, y),
                        Size::new(
                            count * advance as u32,
                            convert::length(line_px),
                        ),
                    );

                    if fill.is_some() {
                        self.push(
                            rect,
                            Some(clip),
                            Primitive::Quad(Quad {
                                rect,
                                radii: [0; 4],
                                fill,
                                border: None,
                                antialias: false,
                            }),
                        );
                    }
                }

                if let Some(paint) =
                    span.color.map_or(default_paint, Paint::new)
                {
                    self.push_run(
                        content,
                        start,
                        end,
                        span_x,
                        glyph_y,
                        mono,
                        paint,
                        span.underline,
                        span.strikethrough,
                        clip,
                    );
                }
            }
        }
    }

    fn fill_editor(
        &mut self,
        _editor: &(),
        _position: iced_core::Point,
        _color: Color,
        _clip_bounds: iced_core::Rectangle,
    ) {
    }

    fn fill_text(
        &mut self,
        text: text::Text<String, Font>,
        position: iced_core::Point,
        color: Color,
        clip_bounds: iced_core::Rectangle,
    ) {
        if text.font == ICON_FONT {
            self.fill_icons(&text, position, color, clip_bounds);
            return;
        }

        let paragraph = Paragraph::<F>::with_text(text.as_ref());
        let size = paragraph.min_bounds();

        let x = match text.align_x {
            Alignment::Center => position.x - size.width / 2.0,
            Alignment::Right => position.x - size.width,
            Alignment::Default | Alignment::Left | Alignment::Justified => {
                position.x
            }
        };
        let y = match text.align_y {
            alignment::Vertical::Top => position.y,
            alignment::Vertical::Center => position.y - size.height / 2.0,
            alignment::Vertical::Bottom => position.y - size.height,
        };

        self.fill_paragraph(
            &paragraph,
            iced_core::Point::new(x, y),
            color,
            clip_bounds,
        );
    }
}

impl<C: DisplayColor, F: FontProvider> Renderer<C, F> {
    /// Draws the characters of the [`ICON_FONT`] as vector icons, each in a
    /// square as wide as the text size, centred in its line.
    fn fill_icons(
        &mut self,
        text: &text::Text<String, Font>,
        position: iced_core::Point,
        color: Color,
        clip_bounds: iced_core::Rectangle,
    ) {
        let Some(paint) = Paint::new(color) else {
            return;
        };

        let side = text.size.0;
        let line = text.line_height.to_absolute(text.size).0.max(side);
        let count = text.content.chars().count() as f32;
        let width = side * count;

        let x = match text.align_x {
            Alignment::Center => position.x - width / 2.0,
            Alignment::Right => position.x - width,
            Alignment::Default | Alignment::Left | Alignment::Justified => {
                position.x
            }
        };
        let y = match text.align_y {
            alignment::Vertical::Top => position.y,
            alignment::Vertical::Center => position.y - line / 2.0,
            alignment::Vertical::Bottom => position.y - line,
        } + (line - side) / 2.0;

        let transformation = self.transformation();
        let clip = convert::rectangle(clip_bounds * transformation);

        for (i, c) in text.content.chars().enumerate() {
            let Some(kind) = IconKind::from_char(c) else {
                continue;
            };

            let origin =
                iced_core::Point::new(x + i as f32 * side, y) * transformation;
            let fixed = ONE as f32;
            let polygon = kind.polygon(
                Point::new(
                    convert::coord(origin.x * fixed),
                    convert::coord(origin.y * fixed),
                ),
                convert::coord(side * transformation.scale_factor() * fixed),
                paint,
                self.antialiasing,
            );

            let Some(bounds) = polygon::bounds(&polygon.points) else {
                continue;
            };

            self.push(bounds, Some(clip), Primitive::Polygon(polygon));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_run(
        &mut self,
        content: &alloc::rc::Rc<str>,
        start: usize,
        end: usize,
        x: i32,
        y: i32,
        mono: &'static embedded_graphics::mono_font::MonoFont<'static>,
        paint: Paint<C>,
        underline: bool,
        strikethrough: bool,
        clip: Rectangle,
    ) {
        let text = &content[start..end];
        let visible = text.trim_end();

        if visible.is_empty() && !underline && !strikethrough {
            return;
        }

        let count = if underline || strikethrough {
            text.chars().count()
        } else {
            visible.chars().count()
        } as u32;

        let bounds = Rectangle::new(
            Point::new(x, y),
            Size::new(
                count * font::advance(mono),
                mono.character_size.height + 2,
            ),
        );

        self.push(
            bounds,
            Some(clip),
            Primitive::Text(TextRun {
                content: alloc::rc::Rc::clone(content),
                start: start as u32,
                end: (start
                    + if underline || strikethrough {
                        text.len()
                    } else {
                        visible.len()
                    }) as u32,
                origin: Point::new(x, y),
                font: mono,
                paint,
                underline,
                strikethrough,
            }),
        );
    }
}
