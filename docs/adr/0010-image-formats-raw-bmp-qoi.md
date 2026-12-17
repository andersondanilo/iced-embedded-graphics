# 10. Image formats: raw, BMP and QOI

Date: 2026-12-15

## Status

Accepted. Amended by
[ADR 0029](0029-resumable-qoi-decoding-across-strips.md): QOI decoding
continues from a strip to the next.

## Context

The fork's `image::Handle` has three variants: `Bytes` (encoded), `Rgba`
(decoded RGBA8888) and `Raw { format, .. }` with display-friendly formats
(`Rgb565Le/Be`, `Rgb888`, `Rgba8888`, `Gray8`, `BinaryColor`). There is no
room for decoded copies of images in RAM, and PNG/JPEG decoders are large.
Images usually live in flash (`Bytes::from_static(include_bytes!(..))`).

`image::Renderer::load_image` must return an `image::Allocation`, which can
only be created through the `unsafe fn image::allocate`, while the crate
denies `unsafe` code.

## Decision

- With the `image` feature, the renderer implements `image::Renderer` with
  `Handle` as the handle type.
- Supported data: `Raw` (all formats; rows are `Format::row_bytes(width)`
  bytes, 1-bit rows padded to whole bytes, MSB first), `Rgba`, and `Bytes`
  holding **BMP** (`tinybmp`) or **QOI** (`tinyqoi`), detected by their magic
  bytes. Anything else is `image::Error::Invalid`.
- Images are never decoded into RAM. They are sampled while drawing each
  strip: random-access formats (raw, RGBA, BMP) only read the source rows that
  map into the strip; QOI is a stream, so it is decoded from the start up to
  the last visible row.
- Scaling to the layout bounds is nearest neighbour, by mapping every source
  pixel to a block of destination pixels (integer math). `FilterMethod`,
  `rotation` and `border_radius` are ignored; `opacity` and per-pixel alpha
  (RGBA) are blended.
- `load_image`/`allocate_image` validate the data and call
  `image::allocate` in a single, documented `#[allow(unsafe_code)]` block:
  the allocation's contract ("the handle is allocated in memory") always
  holds because handle data is always in memory (`Bytes`).

## Consequences

- No RAM is used for images beyond the strip buffer; `Raw` images in the
  display's format are the fastest path.
- QOI images taller than a strip are decoded once per strip; prefer `Raw` or
  BMP for large images when presenting in small strips.
- PNG, JPEG and GIF are not supported; convert assets at build time.
- The crate contains exactly one `unsafe` block, required by the fork's API.
