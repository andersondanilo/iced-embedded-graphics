# 17. Per-strip polygon fingerprints

Date: 2026-12-15

## Status

Accepted

Amends [ADR 0015](0015-damage-tracking-with-strip-fingerprints.md).

## Context

With ADR 0015, every item contributes one fingerprint to every strip its
clip touches. Canvas shapes are often tall single polygons (a gauge arc on a
round 240×240 display spans almost every strip), so dragging the end of an
arc resent 13 of 15 strips per frame in the round thermostat, though only a
small part of the screen changed. Worse, an item's clip is intersected with
its bounds, and those bounds grow and shrink with the shape.

## Decision

- Polygons are fingerprinted **per strip**: a strip's fingerprint covers the
  paint, the flags, the layer clip intersected with the strip, and, in
  order, only the edges whose vertical extent reaches a sample row of that
  strip. This is exact: the rasterizer only uses those edges for those rows.
- Polygons keep the clip of the layer they were drawn in (before
  intersecting with their bounds) in `Polygon::layer_clip`, set by
  `Renderer::push`, and damage tracking hashes that instead of the
  bounds-dependent item clip.
- Other primitives (quads, text runs, images) stay fingerprinted as a whole;
  they are small.
- Geometry meant to change incrementally should keep its vertices stable.
  `Path::arc` splits the sweep into equal parts, which moves every vertex
  when the end angle changes; the round example builds its gauge arc from
  vertices at fixed angles instead.

## Consequences

- Dragging the round thermostat's gauge resends 5 of 15 strips instead of
  13 (the arc's end, the knob and the centred value).
- Fingerprinting a polygon costs one pass over its edges, plus one hash per
  strip it spans, and a reusable `Vec<u64>` in the renderer.
- Shapes whose vertices all move still damage every strip they cross; the
  benefit depends on how the application builds its paths.
