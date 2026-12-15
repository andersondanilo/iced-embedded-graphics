# 9. Canvas via lyon flattening and scanline fill

Date: 2026-12-15

## Status

Accepted. Anti-aliasing amended by
[ADR 0013](0013-antialiased-geometry.md).

## Context

The `canvas` widget needs `iced_graphics::geometry::Renderer`: a `Frame`
backend that fills and strokes `Path`s (built with `lyon_path`), draws text,
supports transforms (translate, rotate, scale) and clipping, and a
`Geometry` type that `canvas::Cache` can keep between frames. `embedded-graphics`
primitives cannot fill arbitrary paths, and full tessellation (`lyon_tessellation`)
is large for a microcontroller.

## Decision

- **Recording** (`Frame`, float, done once per cache rebuild): paths are
  flattened with `lyon_path`'s `flattened(0.25 px)` iterator through the
  frame's affine transform.
  - Fills keep their contours and fill rule (non-zero / even-odd).
  - Strokes are dashed (`LineDash`) and turned into polygons right away:
    one quad per segment plus 12-gon discs for joins (thick lines only) and
    round caps; square caps extend the ends. All pieces have the same
    orientation and are filled with the non-zero rule, so overlaps union and
    translucent strokes blend once. Joins are always round; `LineJoin` is
    ignored.
  - Text keeps its `geometry::Text` with the position transformed (it is not
    rotated or scaled).
- `Geometry` is an `Rc<[Shape]>`; `Cached` just clones the `Rc`, so cached
  canvases cost nothing to reuse.
- **Drawing** (`draw_geometry`): the renderer's transform is applied and
  vertices are converted to 28.4 fixed point (`i32`), giving a `Polygon`
  primitive in the display list. Text goes through the normal text path.
- **Rasterizing**: an integer scanline fill samples pixel centres; for each
  row it intersects every edge, sorts crossings and fills spans according to
  the fill rule. No anti-aliasing.
- Gradients are approximated by the average of their stops (ADR 0011).

## Consequences

- No extra dependencies beyond `lyon_path`, which the fork already uses.
- Canvas output is aliased (pixel-exact edges), consistent with the rest of
  the renderer and cheap without an FPU.
- Rasterizing is O(rows × edges) per polygon per strip; fine for gauges and
  charts, slow for very complex paths. An active-edge table can be added
  later if profiling shows the need.
- Rotated text and image drawing in canvases are not supported yet.
