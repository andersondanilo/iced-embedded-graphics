# 11. Unsupported features: shadows, gradients, rotation, anti-aliasing, damage tracking

Date: 2026-12-15

## Status

Accepted. The anti-aliasing item is superseded by
[ADR 0013](0013-antialiased-geometry.md), the damage tracking item by
[ADR 0015](0015-damage-tracking-with-strip-fingerprints.md), and the gradient
item for quad backgrounds by
[ADR 0021](0021-linear-gradients-for-quad-backgrounds.md).

## Context

Upstream iced renderers (wgpu, tiny-skia) support box shadows, linear
gradients, rotated images, sub-pixel anti-aliasing and incremental redraws.
Each of these costs code size, RAM or (soft-)float work per pixel on the
ESP32-C2, and most are hard to see on small low-DPI panels. The first
version should be small and predictable, and the gaps should be explicit.

## Decision

The first version deliberately does **not** implement:

- **Shadows**: `Quad::shadow` is ignored.
- **Gradients**: quad backgrounds and canvas fills/strokes with a gradient
  are drawn with the average color of the gradient's stops.
- **Anti-aliasing**: quads, canvas paths and icons are aliased; edges are
  sampled at pixel centres. Text is bitmap text.
- **Rotation and non-uniform scaling** of images and text: `Image::rotation`,
  `FilterMethod` (always nearest neighbour) and `border_radius` of images are
  ignored; renderer transformations only translate and scale uniformly;
  canvas text is positioned but not rotated or scaled; `Frame::draw_image`
  draws nothing.
- **Damage tracking**: every `present` redraws the full screen.
  Applications should call it only when `is_redraw_needed` says so.
- **`text_editor`** (see ADR 0008), per-span fonts and sizes in rich text,
  and `LineJoin` (strokes always use round joins, see ADR 0009).

Each of these can be added later behind the existing display list without
changing the public API; doing so needs a new ADR that supersedes the
relevant part of this one.

## Consequences

- The renderer stays small (about 126 KB of `.text` for a full demo,
  including iced itself) and uses integer math in all raster loops.
- Some iced themes and widgets look flatter than upstream (no shadows,
  averaged gradients, aliased rounded corners).
- Full-screen redraws cost bus bandwidth on SPI displays; damage tracking is
  the first candidate for future work.
