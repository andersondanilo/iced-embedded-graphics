# 5. Integer coordinates at record time

Date: 2026-12-15

## Status

Accepted

## Context

iced lays out and draws with `f32` coordinates. The ESP32-C2 has no FPU, so
every float operation is a software routine. The display list is replayed
once per strip, so any float work in the raster code would be repeated many
times per frame.

## Decision

- When a primitive is recorded, its geometry is transformed with the current
  `Transformation`, rounded to whole pixels (edges are rounded independently,
  so adjacent rectangles do not overlap or leave gaps) and clamped to ±2²⁰ to
  avoid integer overflow.
- The display list and the raster code only use integers
  (`embedded_graphics` `Point`, `Size`, `Rectangle`).
- Clip rectangles (layers and widget viewports) are transformed and rounded
  the same way and intersected at record time.

## Consequences

- No floats in per-pixel or per-strip code.
- No sub-pixel positioning or anti-aliasing of rectangle edges; everything is
  pixel aligned (equivalent to iced's `crisp` snapping), which suits small
  low-DPI displays.
- Transformations are limited to translation and uniform scale; text and
  images are positioned, not scaled, by the scale factor.
