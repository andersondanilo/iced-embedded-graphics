# 22. Ordered dithering for gradients

Date: 2026-12-15

## Status

Accepted

Amends [ADR 0021](0021-linear-gradients-for-quad-backgrounds.md).

## Context

ADR 0021 converts each gradient pixel straight to the display format.
RGB565 keeps 32 levels of red and blue (64 of green), so a dark, subtle
gradient on a 240 px panel shows as a few wide bands (about 25 px each in
the round thermostat's background).

## Decision

- Gradient pixels are dithered with a 4×4 Bayer matrix before being
  converted: each 8-bit channel gets an offset spread over one level of the
  display format, so neighbouring pixels pick the levels below and above
  the exact color and average to it.
- The levels of the display format are measured once, in `Renderer::new`,
  by converting every 8-bit value of each channel to the format and back.
  Formats with 8 bits per channel are not dithered; 1-bit formats get
  ordered-dither gray levels.
- Vertical gradients keep their row-at-a-time path: a row repeats four
  precomputed colors.
- Only gradients are dithered; solid colors, text and images are not.

## Consequences

- Gradients look smooth on RGB565 (the mean of each 4×4 block is within one
  8-bit step of the exact color) at the cost of a fine, fixed texture.
- The texture is fixed to screen coordinates, so it does not shimmer, and
  damage tracking is unaffected.
- `Renderer::new` does 768 color conversions once.
