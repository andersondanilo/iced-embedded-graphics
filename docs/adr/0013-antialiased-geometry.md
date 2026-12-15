# 13. Anti-aliased geometry

Date: 2026-12-15

## Status

Accepted

Supersedes the "no anti-aliasing" parts of
[ADR 0009](0009-canvas-via-lyon-flattening-and-scanline-fill.md) and
[ADR 0011](0011-unsupported-features-shadows-gradients-rotation.md).

## Context

The first version drew everything aliased. On small round displays such as
the ESP32-2424S012 (240×240 GC9A01), rounded widgets (radios, togglers,
slider handles, pill buttons) and canvas arcs and circles look visibly
jagged. The renderer already blends per pixel in the strip buffer (ADR 0004),
so the missing piece is computing how much of each edge pixel a shape covers,
without floats and without extra RAM beyond a row.

## Decision

- **Rounded quads**: corner pixels are sampled on a 4×4 grid against the
  corner circles (integer squared distances). Only the columns covered by a
  corner in each row are sampled; the rest of the row is a plain span, so
  straight edges and interiors are identical to the aliased path. Borders
  use `coverage(outer) − coverage(inner)`; the inner corner circle shares the
  outer one's centre.
- **Polygons** (canvas fills and strokes, icons): the scanline rasterizer
  samples 4 sub-rows per pixel row and takes exact horizontal coverage from
  the 28.4 fixed point crossings. Coverage collects in a one-row accumulator
  (partial pixels plus a difference array for fully covered runs, owned by
  the strip `Surface` and reused), then each pixel is blended once. Fully
  covered runs are written as spans.
- **Icons** are now polygons (the checkmark is two thick segments and a join),
  so they share the polygon path instead of `embedded-graphics` primitives.
- Text stays bitmap and aliased: `MonoFont` glyphs are 1-bit. Anti-aliased
  text needs a different font format and is a separate decision.
- Anti-aliasing is **on by default** and can be turned off at runtime with
  `Renderer::with_antialiasing(false)` (e.g. for `BinaryColor` displays);
  the flag is captured in each primitive when it is recorded.

## Consequences

- Smooth corners, arcs and icons with integer math only; output is still
  identical whether a frame is presented in one strip or many.
- Polygon filling costs about 4× the edge intersections of the aliased path;
  rounded quads cost 16 samples per corner pixel. Interiors cost the same.
- Adjacent anti-aliased shapes that share an edge can show a faint seam
  (each edge is blended separately). Widgets rarely do this.
- Code size went down slightly (icons no longer use `embedded-graphics`
  primitives); the extra RAM is one row of `i32` per strip.
