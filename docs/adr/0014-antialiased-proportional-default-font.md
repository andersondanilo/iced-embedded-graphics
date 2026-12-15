# 14. Anti-aliased proportional default font

Date: 2026-12-15

## Status

Accepted

Amends [ADR 0006](0006-monofont-text-and-static-font-provider.md): the
`FontProvider` returns a `Face` instead of a `MonoFont`, and the default
font is no longer monospaced.

## Context

After ADR 0013, text was the only aliased part of the UI. `MonoFont` glyphs
are 1-bit and monospaced, which looks dated and wastes horizontal space on
small screens (e.g. 240×240). Rasterizing TrueType fonts at runtime
(`fontdue`, `rusttype`, `embedded-ttf`) needs floats and RAM, both scarce on
the ESP32-C2/C3.

## Decision

- **Format**: a small binary format, EGF, generated ahead of time by
  `tools/fontgen` with `fontdue`: a 16-byte header (size, ascent, descent,
  glyph count), one 16-byte record per glyph sorted by code point (bitmap
  offset, size, bearing, whole-pixel advance), and 4-bit coverage bitmaps.
  `GrayFont::new` is a `const fn` over `include_bytes!` data, so fonts stay
  in flash and invalid files fail to compile. Glyphs are found by binary
  search; missing characters draw as `?`.
- **Typeface**: Fira Sans Regular and Bold (SIL Open Font License 1.1; the
  font upstream iced bundles), Latin-1 plus common typographic characters
  (– — ‘ ’ “ ” • … € −). The TTFs and the license live in `tools/fontgen/fonts`
  and the license is also next to the generated files.
- **Sizes**: regular 10, 12, 14, 16, 18, 20, 24, 32 px and bold 12, 14, 16,
  20, 24 px are bundled as `pub static`s in `fonts::fira_sans`; only fonts
  that are referenced get linked. `DefaultFonts` uses the closest of regular
  12/14/16/20/24 and bold 14/16/20 (≈120 KB of flash).
- **Faces**: `FontProvider::resolve` returns a `Face`, either
  `Face::Gray(&GrayFont)` or `Face::Mono(&MonoFont)`. `Font::MONOSPACE` keeps
  the `embedded-graphics` mono fonts.
- **Layout**: paragraphs measure whole-pixel advances per glyph (no kerning,
  no shaping); wrapping, alignment, hit testing and cursor positions work in
  pixels for both faces.
- **Drawing**: glyph pixels blend with `coverage × 17` as alpha in the strip
  buffer, in sRGB space without gamma correction.

## Consequences

- Text is smooth and proportional by default, with no float work at draw
  time; integer advances keep layout and drawing consistent.
- The default fonts cost about 120 KB of flash (more with a custom provider
  that uses the larger sizes); RAM use is unchanged.
- Text sizes still snap to the generated sizes; new sizes, glyphs or
  typefaces mean regenerating with `cargo run -p fontgen` (or a custom
  `FontProvider` with your own EGF files).
- Custom `FontProvider`s written for ADR 0006 must wrap their font in
  `Face::Mono` (or use `.into()`): a breaking change.
- No kerning and no gamma correction: light text on dark backgrounds can look
  slightly thin. Both can be added to the generator later.
