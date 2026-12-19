//! Paragraph layout with bitmap fonts.
use crate::text::font::{DefaultFonts, Face, FontProvider};

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::fmt;
use core::marker::PhantomData;
use iced_core::alignment;
use iced_core::text::{
    self, Alignment, Difference, Hit, LineHeight, Shaping, Span, Text, Wrapping,
};
use iced_core::{Color, Font, Pixels, Point, Rectangle, Size};

/// A paragraph laid out with a bitmap [`Face`].
///
/// Glyphs have whole-pixel advances (no kerning or shaping): lines are split
/// at `\n` and wrapped to the available width according to the [`Wrapping`]
/// strategy.
pub struct Paragraph<F = DefaultFonts> {
    content: Rc<str>,
    spans: Vec<SpanStyle>,
    lines: Vec<Line>,
    font: Font,
    face: Face,
    size: Pixels,
    line_height: LineHeight,
    align_x: Alignment,
    align_y: alignment::Vertical,
    wrapping: Wrapping,
    shaping: Shaping,
    bounds: Size,
    min_bounds: Size,
    _fonts: PhantomData<fn() -> F>,
}

/// The style of a span of a rich paragraph, over a byte range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpanStyle {
    pub start: usize,
    pub end: usize,
    pub color: Option<Color>,
    pub highlight: Option<text::Highlight>,
    pub underline: bool,
    pub strikethrough: bool,
}

/// A visual line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Line {
    /// Byte range in the content (without the line break).
    pub start: usize,
    pub end: usize,
    /// Characters in the line, including trailing whitespace.
    pub chars: usize,
    /// Characters in the line, without trailing whitespace.
    pub visible: usize,
    /// Width of the line without trailing whitespace, in pixels.
    pub width: f32,
    /// Horizontal offset from alignment, in pixels.
    pub x: f32,
    /// Index of the hard (`\n` separated) line this visual line belongs to.
    pub hard: usize,
    /// Character offset of the line start within its hard line.
    pub column: usize,
    /// Character offset of the line start within the whole content.
    pub offset: usize,
}

impl<F: FontProvider> Paragraph<F> {
    /// Returns the content of the [`Paragraph`].
    pub fn content(&self) -> &str {
        &self.content
    }

    pub(crate) fn shared_content(&self) -> &Rc<str> {
        &self.content
    }

    pub(crate) fn face(&self) -> Face {
        self.face
    }

    pub(crate) fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub(crate) fn spans(&self) -> &[SpanStyle] {
        &self.spans
    }

    /// The height of a line, in logical pixels.
    pub(crate) fn line_px(&self) -> f32 {
        self.line_height.to_absolute(self.size).0
    }

    /// The width of `text`, in pixels.
    fn width(&self, text: &str) -> f32 {
        self.face.width(text) as f32
    }

    /// The column (character index in `line`) closest to `x`, relative to
    /// the line start.
    fn column_at(&self, line: &Line, x: f32) -> usize {
        let mut pen = 0.0;

        for (column, c) in
            self.content[line.start..line.end].chars().enumerate()
        {
            let advance = self.face.advance(c) as f32;

            if x < pen + advance / 2.0 {
                return column;
            }

            pen += advance;
        }

        line.chars
    }

    fn new(
        content: Rc<str>,
        spans: Vec<SpanStyle>,
        text: Text<(), Font>,
    ) -> Self {
        let mut paragraph = Self {
            content,
            spans,
            lines: Vec::new(),
            font: text.font,
            face: F::resolve(text.font, text.size),
            size: text.size,
            line_height: text.line_height,
            align_x: text.align_x,
            align_y: text.align_y,
            wrapping: text.wrapping,
            shaping: text.shaping,
            bounds: text.bounds,
            min_bounds: Size::ZERO,
            _fonts: PhantomData,
        };

        paragraph.layout();
        paragraph
    }

    fn layout(&mut self) {
        let max_width = self.bounds.width + 0.01;

        self.lines.clear();

        let content = Rc::clone(&self.content);
        let mut start = 0;
        let mut offset = 0;

        for (hard, raw) in content.split('\n').enumerate() {
            let end = start + raw.strip_suffix('\r').unwrap_or(raw).len();

            self.wrap(start, end, hard, offset, max_width);

            offset += raw.chars().count() + 1;
            start += raw.len() + 1;
        }

        let width = self
            .lines
            .iter()
            .map(|line| line.width)
            .fold(0.0, iced_core::float::max);

        for line in &mut self.lines {
            let line_width = line.width;

            line.x = match self.align_x {
                Alignment::Center => libm::floorf((width - line_width) / 2.0),
                Alignment::Right => width - line_width,
                Alignment::Default | Alignment::Left | Alignment::Justified => {
                    0.0
                }
            };
        }

        self.min_bounds =
            Size::new(width, self.lines.len() as f32 * self.line_px());
    }

    /// Splits the hard line `[start, end)` into visual lines.
    fn wrap(
        &mut self,
        start: usize,
        end: usize,
        hard: usize,
        offset: usize,
        max_width: f32,
    ) {
        let content = &self.content;
        let face = self.face;
        let mut position = start;
        let mut column = 0;

        loop {
            let rest = &content[position..end];

            // The first character that does not fit (never the first one).
            let mut pen = 0.0;
            let overflow = rest.char_indices().find(|&(i, c)| {
                pen += face.advance(c) as f32;
                i > 0 && pen > max_width
            });

            let cut = match overflow {
                Some((cut, _)) if self.wrapping != Wrapping::None => {
                    position + cut
                }
                _ => {
                    self.lines.push(line(
                        face, content, position, end, hard, column, offset,
                    ));
                    return;
                }
            };

            let window_end =
                cut + content[cut..].chars().next().map_or(0, char::len_utf8);
            let last_space = content[position..window_end]
                .char_indices()
                .rev()
                .find(|(_, c)| c.is_whitespace())
                .map(|(i, _)| position + i)
                .filter(|&i| i > position);

            let mut next = match (self.wrapping, last_space) {
                (Wrapping::Glyph, _) => cut,
                (_, Some(space)) => space,
                (Wrapping::WordOrGlyph, None) => cut,
                (_, None) => content[cut..end]
                    .char_indices()
                    .find(|(_, c)| c.is_whitespace())
                    .map_or(end, |(i, _)| cut + i),
            };

            // Trailing whitespace stays at the end of the line it breaks.
            next += content[next..end]
                .chars()
                .take_while(|c| c.is_whitespace())
                .map(char::len_utf8)
                .sum::<usize>();

            let visual =
                line(face, content, position, next, hard, column, offset);
            column += visual.chars;
            self.lines.push(visual);

            if next >= end {
                return;
            }

            position = next;
        }
    }

    /// Returns the visual line at the given `y`, clamped.
    fn row_at(&self, y: f32) -> usize {
        let row = libm::floorf(y / self.line_px());

        if row < 0.0 {
            0
        } else {
            (row as usize).min(self.lines.len().saturating_sub(1))
        }
    }
}

fn line(
    face: Face,
    content: &str,
    start: usize,
    end: usize,
    hard: usize,
    column: usize,
    hard_offset: usize,
) -> Line {
    let text = &content[start..end];
    let chars = text.chars().count();
    let visible_text = text.trim_end();
    let visible = visible_text.chars().count();

    Line {
        start,
        end,
        chars,
        visible,
        width: face.width(visible_text) as f32,
        x: 0.0,
        hard,
        column,
        offset: hard_offset + column,
    }
}

impl<F: FontProvider> text::Paragraph for Paragraph<F> {
    type Font = Font;

    fn with_text(text: Text<&str, Font>) -> Self {
        Self::new(Rc::from(text.content), Vec::new(), text.with_content(()))
    }

    fn with_spans<Link>(text: Text<&[Span<'_, Link, Font>], Font>) -> Self {
        let mut content = alloc::string::String::new();
        let mut spans = Vec::with_capacity(text.content.len());

        for span in text.content {
            let start = content.len();
            content.push_str(&span.text);

            spans.push(SpanStyle {
                start,
                end: content.len(),
                color: span.color,
                highlight: span.highlight,
                underline: span.underline,
                strikethrough: span.strikethrough,
            });
        }

        Self::new(Rc::from(content), spans, text.with_content(()))
    }

    fn resize(&mut self, new_bounds: Size) {
        if self.bounds != new_bounds {
            self.bounds = new_bounds;
            self.layout();
        }
    }

    fn compare(&self, text: Text<(), Font>) -> Difference {
        if self.font != text.font
            || self.size != text.size
            || self.line_height != text.line_height
            || self.align_x != text.align_x
            || self.align_y != text.align_y
            || self.wrapping != text.wrapping
            || self.shaping != text.shaping
        {
            Difference::Shape
        } else if self.bounds != text.bounds {
            Difference::Bounds
        } else {
            Difference::None
        }
    }

    fn size(&self) -> Pixels {
        self.size
    }

    fn font(&self) -> Font {
        self.font
    }

    fn line_height(&self) -> LineHeight {
        self.line_height
    }

    fn align_x(&self) -> Alignment {
        self.align_x
    }

    fn align_y(&self) -> alignment::Vertical {
        self.align_y
    }

    fn wrapping(&self) -> Wrapping {
        self.wrapping
    }

    fn shaping(&self) -> Shaping {
        self.shaping
    }

    fn bounds(&self) -> Size {
        self.bounds
    }

    fn min_bounds(&self) -> Size {
        self.min_bounds
    }

    fn hit_test(&self, point: Point) -> Option<Hit> {
        let line = self.lines.get(self.row_at(point.y))?;
        let column = self.column_at(line, point.x - line.x);

        Some(Hit::CharOffset(line.offset + column))
    }

    fn hit_span(&self, point: Point) -> Option<usize> {
        if point.y < 0.0 || point.y >= self.min_bounds.height {
            return None;
        }

        let line = self.lines.get(self.row_at(point.y))?;
        let x = point.x - line.x;

        if x < 0.0 || x >= line.width {
            return None;
        }

        let mut pen = 0.0;
        let (index, _) = self.content[line.start..line.end]
            .char_indices()
            .find(|&(_, c)| {
                pen += self.face.advance(c) as f32;
                x < pen
            })?;
        let byte = line.start + index;

        self.spans
            .iter()
            .position(|span| span.start <= byte && byte < span.end)
    }

    fn span_bounds(&self, index: usize) -> Vec<Rectangle> {
        let Some(span) = self.spans.get(index) else {
            return Vec::new();
        };

        let line_px = self.line_px();

        self.lines
            .iter()
            .enumerate()
            .filter_map(|(row, line)| {
                let start = span.start.max(line.start);
                let end = span.end.min(line.end);

                if start >= end {
                    return None;
                }

                Some(Rectangle::new(
                    Point::new(
                        line.x + self.width(&self.content[line.start..start]),
                        row as f32 * line_px,
                    ),
                    Size::new(self.width(&self.content[start..end]), line_px),
                ))
            })
            .collect()
    }

    fn grapheme_position(&self, line: usize, index: usize) -> Option<Point> {
        let mut rows = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, visual)| visual.hard == line)
            .peekable();

        let (mut row, mut visual) = *rows.peek()?;

        for (r, v) in rows {
            if index < v.column {
                break;
            }

            (row, visual) = (r, v);
        }

        // Characters past the end of the line (e.g. trailing spaces of the
        // last visual line) advance like spaces.
        let columns = index - visual.column;
        let text = &self.content[visual.start..visual.end];
        let inside: f32 = text
            .chars()
            .take(columns)
            .map(|c| self.face.advance(c) as f32)
            .sum();
        let beyond = columns.saturating_sub(visual.chars) as f32
            * self.face.advance(' ') as f32;

        Some(Point::new(
            visual.x + inside + beyond,
            row as f32 * self.line_px(),
        ))
    }
}

impl<F: FontProvider> Default for Paragraph<F> {
    fn default() -> Self {
        Self::new(
            Rc::from(""),
            Vec::new(),
            Text {
                content: (),
                bounds: Size::INFINITE,
                size: Pixels(16.0),
                line_height: LineHeight::default(),
                font: Font::DEFAULT,
                align_x: Alignment::Default,
                align_y: alignment::Vertical::Top,
                shaping: Shaping::default(),
                wrapping: Wrapping::default(),
            },
        )
    }
}

impl<F> Clone for Paragraph<F> {
    fn clone(&self) -> Self {
        Self {
            content: Rc::clone(&self.content),
            spans: self.spans.clone(),
            lines: self.lines.clone(),
            font: self.font,
            face: self.face,
            size: self.size,
            line_height: self.line_height,
            align_x: self.align_x,
            align_y: self.align_y,
            wrapping: self.wrapping,
            shaping: self.shaping,
            bounds: self.bounds,
            min_bounds: self.min_bounds,
            _fonts: PhantomData,
        }
    }
}

impl<F> fmt::Debug for Paragraph<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Paragraph")
            .field("content", &self.content)
            .field("lines", &self.lines.len())
            .field("min_bounds", &self.min_bounds)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::text::Paragraph as _;

    type P = Paragraph<DefaultFonts>;

    // At size 16, monospace text uses the 9x15 font: 9 px per glyph.
    fn text(content: &str, width: f32, wrapping: Wrapping) -> P {
        P::with_text(Text {
            content,
            bounds: Size::new(width, f32::INFINITY),
            size: Pixels(16.0),
            line_height: LineHeight::Absolute(Pixels(20.0)),
            font: Font::MONOSPACE,
            align_x: Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Basic,
            wrapping,
        })
    }

    fn lines(p: &P) -> Vec<&str> {
        p.lines.iter().map(|l| &p.content[l.start..l.end]).collect()
    }

    #[test]
    fn measures_single_lines() {
        let p = text("Hello", f32::INFINITY, Wrapping::Word);

        assert_eq!(p.min_bounds(), Size::new(45.0, 20.0));
    }

    #[test]
    fn empty_text_has_one_line() {
        let p = text("", f32::INFINITY, Wrapping::Word);

        assert_eq!(p.min_bounds(), Size::new(0.0, 20.0));
    }

    #[test]
    fn wraps_at_words() {
        let p = text("hello big world", 9.0 * 9.0, Wrapping::Word);

        assert_eq!(lines(&p), ["hello big ", "world"]);
        assert_eq!(p.min_bounds(), Size::new(81.0, 40.0));
    }

    #[test]
    fn long_words_overflow_or_break() {
        let p = text("abcdefgh ij", 4.0 * 9.0, Wrapping::Word);
        assert_eq!(lines(&p), ["abcdefgh ", "ij"]);

        let p = text("abcdefgh ij", 4.0 * 9.0, Wrapping::WordOrGlyph);
        assert_eq!(lines(&p), ["abcd", "efgh ", "ij"]);

        let p = text("abcdefgh ij", 4.0 * 9.0, Wrapping::Glyph);
        assert_eq!(lines(&p), ["abcd", "efgh ", "ij"]);

        let p = text("abcdefgh ij", 4.0 * 9.0, Wrapping::None);
        assert_eq!(lines(&p), ["abcdefgh ij"]);
    }

    #[test]
    fn hard_breaks() {
        let p = text("a\r\nbc\n", f32::INFINITY, Wrapping::Word);

        assert_eq!(lines(&p), ["a", "bc", ""]);
        assert_eq!(p.lines[1].offset, 3);
    }

    #[test]
    fn hit_testing_and_positions() {
        let p = text("hello big world", 9.0 * 9.0, Wrapping::Word);

        assert_eq!(p.hit_test(Point::new(0.0, 0.0)), Some(Hit::CharOffset(0)));
        assert_eq!(p.hit_test(Point::new(14.0, 5.0)), Some(Hit::CharOffset(2)));
        assert_eq!(
            p.hit_test(Point::new(10.0, 25.0)),
            Some(Hit::CharOffset(11))
        );
        assert_eq!(
            p.hit_test(Point::new(500.0, 25.0)),
            Some(Hit::CharOffset(15))
        );

        assert_eq!(p.grapheme_position(0, 0), Some(Point::new(0.0, 0.0)));
        assert_eq!(p.grapheme_position(0, 3), Some(Point::new(27.0, 0.0)));
        assert_eq!(p.grapheme_position(0, 12), Some(Point::new(18.0, 20.0)));
        assert_eq!(p.grapheme_position(0, 15), Some(Point::new(45.0, 20.0)));
        assert_eq!(p.grapheme_position(1, 0), None);
    }

    #[test]
    fn trailing_spaces_keep_their_position() {
        let p = text("ab  ", f32::INFINITY, Wrapping::Word);

        assert_eq!(p.grapheme_position(0, 4), Some(Point::new(36.0, 0.0)));
        assert_eq!(p.min_bounds().width, 18.0);
    }

    #[test]
    fn centered_lines() {
        let mut p = P::with_text(Text {
            content: "abc\na",
            bounds: Size::INFINITE,
            size: Pixels(16.0),
            line_height: LineHeight::default(),
            font: Font::MONOSPACE,
            align_x: Alignment::Center,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Basic,
            wrapping: Wrapping::Word,
        });

        assert_eq!(p.lines[1].x, 9.0);

        p.resize(Size::new(10.0, 100.0));
        assert_eq!(lines(&p), ["abc", "a"]);
    }

    #[test]
    fn spans() {
        let spans: [Span<'_, (), Font>; 2] =
            [Span::new("ab "), Span::new("cd").color(Color::WHITE)];

        let p = P::with_spans(Text {
            content: &spans[..],
            bounds: Size::new(4.0 * 9.0, f32::INFINITY),
            size: Pixels(16.0),
            line_height: LineHeight::Absolute(Pixels(20.0)),
            font: Font::MONOSPACE,
            align_x: Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Basic,
            wrapping: Wrapping::Word,
        });

        assert_eq!(p.content(), "ab cd");
        assert_eq!(lines(&p), ["ab ", "cd"]);
        assert_eq!(p.hit_span(Point::new(1.0, 1.0)), Some(0));
        assert_eq!(p.hit_span(Point::new(10.0, 21.0)), Some(1));
        assert_eq!(p.hit_span(Point::new(30.0, 1.0)), None);
        assert_eq!(
            p.span_bounds(1),
            [Rectangle::new(Point::new(0.0, 20.0), Size::new(18.0, 20.0))]
        );
    }

    fn proportional(content: &str, width: f32) -> P {
        P::with_text(Text {
            content,
            bounds: Size::new(width, f32::INFINITY),
            size: Pixels(16.0),
            line_height: LineHeight::Absolute(Pixels(20.0)),
            font: Font::DEFAULT,
            align_x: Alignment::Default,
            align_y: alignment::Vertical::Top,
            shaping: Shaping::Basic,
            wrapping: Wrapping::Word,
        })
    }

    #[test]
    fn proportional_text_measures_glyph_advances() {
        let narrow = proportional("iiii", f32::INFINITY);
        let wide = proportional("WWWW", f32::INFINITY);

        assert!(narrow.min_bounds().width < wide.min_bounds().width / 2.0);
        assert_eq!(narrow.min_bounds().width, narrow.width("ii") * 2.0);
    }

    #[test]
    fn proportional_wrapping_and_positions() {
        let all = proportional("hello world", f32::INFINITY);
        let hello = all.width("hello ");
        let p = proportional("hello world", hello + 1.0);

        assert_eq!(lines(&p), ["hello ", "world"]);
        assert_eq!(p.grapheme_position(0, 6), Some(Point::new(0.0, 20.0)));

        let x = p.width("wo");
        assert_eq!(p.grapheme_position(0, 8), Some(Point::new(x, 20.0)));
        assert_eq!(
            p.hit_test(Point::new(x + 0.4, 25.0)),
            Some(Hit::CharOffset(8))
        );
    }
}
