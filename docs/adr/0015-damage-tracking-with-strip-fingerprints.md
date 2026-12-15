# 15. Damage tracking with strip fingerprints

Date: 2026-12-15

## Status

Accepted. Amended by [ADR 0017](0017-per-strip-polygon-fingerprints.md):
polygons are fingerprinted per strip.

Supersedes the "damage tracking" item of
[ADR 0011](0011-unsupported-features-shadows-gradients-rotation.md).

## Context

`present` redraws and sends the whole screen. On a 240×240 RGB565 SPI panel
(GC9A01) that is 115 KB per frame, about 12–25 ms of bus time at 40–80 MHz,
plus rasterizing every strip on a CPU without an FPU. Most frames only
change a small part of the screen: a slider handle, a pressed button, a
blinking cursor.

The display list is rebuilt every frame and widgets are deterministic, so an
unchanged area produces the same primitives. Diffing primitives one by one
(matching moved, added and removed items) is complex; comparing what each
strip would draw is simple.

## Decision

- `Renderer::present_damaged(&mut self, target, buffer, background)` uses the
  same strips as `present`. For every strip it computes a 64-bit hash:
  the background, then, in drawing order, a fingerprint of every item whose
  clip touches the strip. Fingerprints are FNV-1a over everything that
  affects pixels: clip rectangle, geometry, colors (via `Rgb888`) and alpha,
  text bytes, font identity (pointer), polygon vertices, image id, flags.
- The renderer keeps the hashes of the previous call (one `u64` per strip).
  Only strips whose hash changed are rasterized and sent. A change in target
  area, strip height or background, or a call to `invalidate()`, sends
  everything.
- `present` stays a full redraw and does not touch the damage state.
- It returns the number of strips sent, for logging and tuning.

## Consequences

- Unchanged frames cost a pass over the display list (hashing) and send
  nothing; small changes send one or a few strips.
- The granularity is the strip: smaller strip buffers mean finer damage but
  more `fill_contiguous` calls.
- A hash collision would leave a stale strip until the next change; with 64
  bits this is negligible for UI use.
- The caller must not draw on the target behind the renderer's back, or must
  call `invalidate()` afterwards.
- Memory: two `Vec<u64>` of one entry per strip (e.g. 15 strips for
  240 rows of 16).
