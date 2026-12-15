# 6. MonoFont text and a static font provider

Date: 2026-12-15

## Status

Accepted. Amended by
[ADR 0014](0014-antialiased-proportional-default-font.md): providers return
a `Face` and the default font is anti-aliased Fira Sans.

## Context

iced's `text::Renderer` needs a font type, a `Paragraph` that measures and
lays out text (`min_bounds`, wrapping, `hit_test`, `grapheme_position`...),
and drawing of paragraphs and plain text. The fork has no font shaping
(`cosmic-text` was removed). On a microcontroller, fonts must live in flash
and measuring must be cheap.

`embedded-graphics` ships monospaced bitmap fonts (`MonoFont`, 4×6 to 10×20,
ASCII and ISO 8859 variants). Proportional fonts (e.g. `u8g2-fonts`) need
per-glyph metrics and more code.

`Paragraph::with_text` is an associated function: paragraphs are created
without access to the renderer. The fork forbids `unsafe` and the target has
no CAS atomics, so there is no safe, portable global to store a font table
configured at runtime.

## Decision

- Text uses `embedded-graphics` `MonoFont`s. Layout counts characters: every
  glyph has the same advance, lines split at `\n` and wrap according to
  iced's `Wrapping` (`Word` overflows long words, `WordOrGlyph` breaks them,
  `Glyph` breaks anywhere, `None` never wraps). Characters (not grapheme
  clusters) are the unit for hit testing and cursor positions.
- `type Font = iced_core::Font`, so every widget and `Font::DEFAULT` work
  unchanged.
- Fonts are resolved by a **type-level** `FontProvider` with an associated
  function `fn resolve(font: Font, size: Pixels) -> &'static MonoFont<'static>`.
  The renderer and its paragraphs are generic over it:
  `Renderer<C, F = DefaultFonts>`, `Paragraph<F>`. No global state.
- `DefaultFonts` uses the ISO 8859-1 (Latin-1) fonts and picks the tallest
  font whose glyph height fits the text size, plus bold/italic variants when
  available. `Family` is ignored.
- Line height follows iced's `LineHeight`; glyphs are centred vertically in
  the line. Paragraph contents are stored as `Rc<str>` and shared with the
  recorded text runs, so drawing a paragraph does not copy its text.
- Rich text spans keep their color, highlight background, underline and
  strikethrough. Per-span font and size are ignored (one font per paragraph).

## Consequences

- Measuring is O(characters), with no float work per glyph.
- Text cannot scale smoothly: sizes snap to the available bitmap fonts, and
  `Transformation` scaling moves text but does not resize it.
- Custom fonts (e.g. generated with `eg-font-converter`) are supported by
  implementing `FontProvider` on a type of your own.
- Complex scripts, ligatures, kerning and right-to-left text are not
  supported; characters outside the font render as `?`.
