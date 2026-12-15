# 4. Generic pixel color and alpha blending

Date: 2026-12-15

## Status

Accepted

## Context

Embedded displays use different pixel formats: RGB565 (most TFTs), RGB888,
grayscale and 1-bit (OLED/e-paper). iced themes use translucent colors (e.g.
hover overlays, disabled states, `Color::from_rgba`), and colors are `f32`
RGBA.

## Decision

- `Renderer<C>` is generic over the display color `C`, bounded by the
  `DisplayColor` trait: `PixelColor + From<Rgb888> + Into<Rgb888>`, blanket
  implemented. All `embedded-graphics` color types qualify.
- Colors are converted once, when a primitive is recorded, into a `Paint<C>`:
  the display color plus an 8-bit alpha. Fully transparent paints are dropped
  at record time.
- Translucent pixels are blended in the strip buffer: destination and source
  are converted to `Rgb888`, mixed per channel with integer math, and
  converted back. Opaque pixels are written directly without conversion.

## Consequences

- One renderer works with any display format, chosen by the application.
- Blending is exact for RGB888, slightly lossy for RGB565 and coarse for
  `BinaryColor` (thresholded); acceptable for UI chrome.
- Blending costs two conversions per translucent pixel; opaque drawing (the
  common case) stays cheap.
