# 27. Damage tracking by columns

Date: 2026-12-16

## Status

Accepted

Amends [ADR 0015](0015-damage-tracking-with-strip-fingerprints.md) and
[ADR 0017](0017-per-strip-polygon-fingerprints.md).

## Context

ADR 0015 and ADR 0017 resend a strip when anything in it changes, across
the whole width of the screen. On a 240×240 round display, moving the end
of the thermostat's arc changes a few dozen columns of 5 strips, but sent
5 × 16 × 240 = 19 200 pixels over SPI. Displays like the GC9A01 and the
ST7789 accept any rectangle (an address window), so sending fewer columns
directly saves bus time.

## Decision

- Alongside its fingerprint, each strip keeps a list of **pieces**: one per
  quad, text run or image (its fingerprint and the columns of its clip), and
  one per polygon edge crossing the strip (the hash of the edge with the
  polygon's paint, flags and layer clip, and the columns of the edge plus
  one pixel on each side for anti-aliasing).
- When a strip's fingerprint changes, the pieces that are in only one of the
  two frames (compared as sorted multisets of hashes) bound the columns that
  can differ. Only that window of the strip is rasterized and sent.
- For polygons this is exact: on a sample row, the winding number of two
  versions of a polygon only differs between their first and last differing
  crossings, and crossings come from edges.
- The whole strip is redrawn when the pieces are the same and only their
  order changed, or when a strip has more than 64 pieces (bounding the
  memory to about 1 KB per strip).

## Consequences

- Dragging the round thermostat's gauge sends about 4 900 pixels instead of
  19 200; a small drag in the extra widgets tour about 12 000 instead of
  26 900.
- `present_damaged` sends rectangles narrower than the target. Every
  `DrawTarget` supports this; drivers that only stream whole rows must use
  `present`.
- The renderer keeps the pieces of the previous frame: up to 16 bytes per
  piece.
- The round app tests compare every damaged frame with a full redraw.
