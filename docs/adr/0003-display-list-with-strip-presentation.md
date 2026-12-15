# 3. Display list with strip presentation

Date: 2026-12-15

## Status

Accepted

## Context

iced's `Program::Renderer` is an associated type that widgets borrow mutably
while drawing, so a renderer cannot easily borrow the display (`DrawTarget`)
for a single frame. The ESP32-C2 has ~272 KB of SRAM: an RGB565 framebuffer
for 320×240 takes 150 KB, which most applications cannot afford. Many SPI
displays (ST7789, ILI9341...) accept a window of pixels streamed with
`fill_contiguous`, and cannot be read back.

The options were:

1. **Immediate mode**: the renderer owns the `DrawTarget` and draws every call
   right away. No extra RAM, but no alpha blending (no read back), overdraw
   goes straight to the slow bus, and the display must accept random writes.
2. **Display list**: record primitives, then replay them into the display.

## Decision

The `Renderer` records a display list (`Vec<Item>`, each with a pre-computed
clip rectangle) and exposes

```rust
fn present<D: DrawTarget<Color = C>>(&self, target: &mut D, buffer: &mut [C], background: Color)
```

`present` splits the target's bounding box into horizontal strips as tall as
the caller's `buffer` allows (`buffer.len() / width` rows). For each strip it
clears the buffer with the background, replays every item whose clip
intersects the strip, and sends the strip with one `fill_contiguous` call.

A buffer as large as the screen is simply the one-strip case; there is a
single code path. The renderer itself never allocates pixel memory.

## Consequences

- RAM use is chosen by the application: e.g. 320×16 RGB565 = 10 KB.
- Alpha blending and overdraw happen in RAM; the display only receives final
  pixels, once, in large bursts (good for SPI/DMA).
- Primitives are replayed once per strip they touch; with very small strips
  the per-item overhead grows (each item is culled by a rectangle test first).
- Every `present` redraws the whole screen. Damage tracking (diffing display
  lists between frames to send only changed strips) can be added later on top
  of the same structure.
- The display list costs heap memory proportional to the number of
  primitives of the current frame; it is reused between frames.
