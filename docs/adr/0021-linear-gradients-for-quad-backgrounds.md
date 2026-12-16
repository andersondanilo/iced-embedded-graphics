# 21. Linear gradients for quad backgrounds

Date: 2026-12-15

## Status

Accepted. Dithering is amended by
[ADR 0022](0022-ordered-dithering-for-gradients.md).

Supersedes the gradient item of
[ADR 0011](0011-unsupported-features-shadows-gradients-rotation.md) for quad
backgrounds. Canvas fills and strokes with a gradient are still averaged.

## Context

iced widgets take a `Background::Gradient` (containers, buttons...), which
ADR 0011 drew with the average color of the stops. Gradient backgrounds are
a cheap way to make a small screen look less flat, and a linear gradient is
an affine function of the pixel position, so it can be drawn with integers.

## Decision

- When a quad with a linear gradient is recorded, the gradient line is
  placed like in iced's renderers (`Radians::to_distance`: through the
  centre of the bounds, at the gradient's angle, reaching their edges) in
  screen pixels, and turned into a `Ramp`: the position along the line at
  the centre of pixel `(x, y)` is `(a·x + b·y + c) / 2¹⁶`, with `a`, `b`,
  `c` integers, and the stops are 16.16 offsets and RGBA8 colors.
- Drawing adds `a` per pixel and interpolates the two surrounding stops with
  8-bit integer math; the color before the first stop and after the last
  extends to the ends. Stop alpha is honoured and combined with the
  anti-aliased corner coverage.
- When `a` is 0 (a vertical gradient, e.g. 0° or 180°) the color is
  computed once per row and drawn as a span, as fast as a solid fill.
- The ramp is part of the quad's damage fingerprint.
- No dithering: the color is converted to the display format per pixel.

## Consequences

- Containers, buttons and other widgets show real gradients, on any pixel
  format.
- Horizontal and diagonal gradients cost an interpolation per pixel; prefer
  vertical gradients for large areas on slow targets.
- Low-depth formats show banding (RGB565 has 32 to 64 levels per channel).
- Canvas gradients remain averaged; extending the ramp to polygon spans is
  possible later with another ADR.
