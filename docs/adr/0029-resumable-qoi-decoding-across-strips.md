# 29. Resumable QOI decoding across strips

Date: 2026-12-16

## Status

Accepted

Amends [ADR 0010](0010-image-formats-raw-bmp-qoi.md): QOI images are no
longer decoded from the start for every strip.

## Context

ADR 0010 samples images while drawing each strip. QOI is a stream, so every
strip decoded the image from its first pixel up to the strip's last visible
row with `tinyqoi`'s pixel iterator: a 240×240 image presented in 16-row
strips was decoded about 8 times per frame.

The iterator cannot be kept from a strip to the next: it borrows the image
data, which belongs to the `Handle` of a display list item, and the crate
does not use `unsafe` to hold such a borrow.

Images also read more than they showed: the source rows and columns were
taken from the clip of the image, not from the part of it inside the strip
(or inside the columns being redrawn, ADR 0027).

## Decision

- QOI pixels are decoded by a small decoder of our own, `QoiCursor`, that
  holds a position in the stream (an offset, the previous pixel, the 64
  color index and the pending run) instead of a borrow. `tinyqoi` still
  validates the file and gives its size; the cursor decodes exactly like
  its iterator (alpha only takes part in the color index), which a test
  checks.
- The rasterizers' scratch memory (`raster::Scratch`: the polygon coverage
  and edge lists, and one `QoiCursor`) is kept from a strip to the next, and
  between frames by `present_damaged`.
- After drawing a QOI image into a strip, the cursor is saved **at the start
  of the last source row drawn**. The next strip continues from it when it
  shows the same image (same `Handle` id) from that row on: scaled up, a
  source row often spans two strips. Otherwise decoding starts again.
- Every image format reads only the source rows and columns that map into
  the visible part of the surface.

## Consequences

- A QOI image drawn in strips from top to bottom is decoded about once per
  frame, plus one source row per strip.
- One cursor is kept (about 300 bytes in the renderer, with the `image`
  feature). Several QOI images side by side in the same strips take turns
  with it, so each is still decoded from the start in every strip; so is a
  strip redrawn alone by damage tracking. `Raw` and BMP stay the formats
  for large images.
- The QOI chunk decoding is duplicated from `tinyqoi` (about 80 lines).
