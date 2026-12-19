# 31. Float math with integers when recording

Date: 2026-12-18

## Status

Accepted

Amended by [ADR 0034](0034-native-floats-where-there-is-an-fpu.md): where
there is an FPU, the conversions use float instructions.

Extends [ADR 0005](0005-integer-coordinates-at-record-time.md): the
conversion from iced's `f32` geometry to the integer display list is itself
done with integers.

## Context

ADR 0005 keeps floats out of the raster code, but recording a frame still
used them: on the ESP32-C2/C3 every `f32` operation is a software routine,
and `libm`'s `sinf`/`cosf` work in emulated `f64`.

An instruction count of one redraw of the round thermostat
(`examples/round-app`) for `riscv32im`, taken with an emulator, showed about
900 000 instructions, 78 % of them in soft-float routines:

- 38 % in `f64` multiplications and additions, all from the `sinf`/`cosf` of
  the vertices of the arc (about 150 angles per frame);
- the rest in `f32` arithmetic: placing each vertex, checking the turning
  direction of each contour, `roundf` and clamping of every coordinate, the
  4×4 matrix product of iced's `Transformation` for every rectangle, and
  `Color::into_rgba8` for every color;
- the ramp of a gradient (more trigonometry) was rebuilt on every frame.

## Decision

- `src/fixed.rs` reads the bits of an `f32` once and continues with
  integers:
  - `round_scaled` rounds `value · 2^shift` like `roundf` + clamp, for pixel
    and sub-pixel coordinates (`convert::coord`, `convert::subpixel`);
  - `unit_to_u8` converts a color channel exactly like
    `(value * 255.0).round() as u8`, including the rounding of the product;
  - `turns` turns an angle into a fraction of a turn in Q32, and
    `sin_cos_q30` gives its sine and cosine from a table of 129 entries (a
    quarter wave, computed at compile time) with a second order correction:
    the error is below 1e-7.
- Arcs and circles of the extra widgets (`shape::Path`) compute their
  vertices in fixed point (angles in Q32 turns, lengths in Q16) and only
  convert the result to the `f32` points of the public API. The number of
  vertices of a circle comes from an integer search instead of `acosf`.
  Their contours are known to turn clockwise, so the area check is skipped.
- The renderer keeps the current transformation as a scale and a
  translation with an `identity` flag (`renderer::Transform`), not as iced's
  matrix: without a transformation, nothing is computed.
- The renderer remembers the gradient ramps of the previous frame and
  reuses those whose gradient and bounds did not change.

## Consequences

- The same redraw takes about 235 000 instructions (3.8 times fewer) and
  touches less code, which matters with the 16 KB flash cache of the
  ESP32-C3. The firmware is slightly smaller (no `sinf`, `cosf`, `acosf` in
  the widgets).
- Results are the same as before: the golden snapshots did not change. The
  vertex count of a circle can differ by one from the old `acosf` formula
  for radii where that formula was within float error of a whole number.
- Angles above 2³¹ radians, and `NaN`, are treated as 0.
- What is left of a redraw is mostly iced's own view, layout and draw code
  (`f32` layout arithmetic), outside this crate.
- `libm` trigonometry is still used where it runs once per interaction
  (`atan2f` of a touch) or in the canvas (`geometry::frame`), not per
  vertex of the extra widgets.
