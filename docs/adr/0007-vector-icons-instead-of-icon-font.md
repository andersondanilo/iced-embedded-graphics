# 7. Vector icons instead of an icon font

Date: 2026-12-15

## Status

Accepted. Icons are drawn as polygons since
[ADR 0013](0013-antialiased-geometry.md).

## Context

iced widgets draw a few icons (checkbox checkmark, pick list arrow,
scrollbar arrows, the iced logo) by calling `fill_text` with
`text::Renderer::ICON_FONT` and characters such as `CHECKMARK_ICON`. Upstream
iced embeds a TrueType icon font. The `embedded-graphics` mono fonts have no
such glyphs (Latin-1 has no ✓ or ▼), and bundling an extra bitmap font per
size costs flash.

## Decision

- `ICON_FONT` is `Font::with_name("iced-embedded-graphics-icons")` and the
  icon constants are private-use code points.
- When `fill_text` receives the icon font, each known code point is recorded
  as an `Icon` primitive in a square as wide as the text size, centred in the
  line and anchored like text. Icons are drawn with `embedded-graphics`
  primitives: a polyline for the checkmark, triangles for arrows and a
  diamond for the logo.
- Unknown characters in the icon font draw nothing.

## Consequences

- Icons scale with the requested size and cost a few hundred bytes of code
  instead of font data.
- Icons are pixel-art approximations; they do not match upstream iced's look
  exactly.
- Applications can still use their own icons with a custom `FontProvider`
  and a regular font; only `ICON_FONT` is special-cased.
