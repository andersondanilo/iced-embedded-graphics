# 34. Native floats where there is an FPU

Date: 2026-12-19

## Status

Accepted

Amends [ADR 0031](0031-float-math-with-integers-when-recording.md) and
rule 3 of [ADR 0033](0033-rules-for-widgets-on-targets-without-an-fpu.md).
Follows iced-nostd's ADR 0004 (native floats where there is an FPU).

## Context

ADR 0031 turned the `f32` conversions of the renderer (`fixed::round_scaled`,
`fixed::to_q16`, `fixed::unit_to_u8`) into integer code that reads the bits
of the value, because on the ESP32-C2/C3 every float operation is a software
routine. The crate also runs on boards with an FPU: ARM64 boards (some
Arduino boards among them), Cortex-M4F/M7, the ESP32/ESP32-S3, RISC-V cores
with the `F` extension, and the host. There, a multiplication, a comparison
and a conversion to an integer are single instructions, and the bit-reading
versions are a few dozen integer instructions with branches.

iced-nostd 0.3 added the same split to `iced_core::float`: it detects the
FPU where stable Rust can see it (aarch64 except `softfloat`, ARM `eabihf`,
x86 with SSE), has an `fpu` feature for the other targets, and exposes the
choice as the `const fn` `iced_core::float::uses_fpu()`.

## Decision

- This crate depends on iced-nostd 0.3 and has an **`fpu`** feature that
  enables `fpu` in `iced_core`, `iced_widget`, `iced_runtime` and
  `iced_graphics`. Like there, it only turns the FPU on; `std` does not
  imply it.
- The choice is made in one place: `iced_core::float::uses_fpu()`. This
  crate does not repeat the target detection, so both crates always agree.
- `fixed::round_clamped` (behind `round_scaled` and `to_q16`) and
  `fixed::unit_to_u8` have a `soft` version (the bit-reading code of ADR
  0031) and a `native` one (a multiplication, comparisons, a conversion and
  a fraction test). The crate functions pick one with `if uses_fpu()`,
  which is a constant: the other branch is removed at compile time.
- Both versions give the same results as `roundf` on the clamped product,
  including `NaN`, infinities, subnormals and halves. The host tests check
  both versions against `roundf` and against each other over every exponent,
  whichever one the build uses.
- What stays integer on every target: `fixed::turns` (it needs more than
  the 24 bits of an `f32`, and `f64` is software on Cortex-M4F),
  `fixed::sin_cos_q30` (a table lookup is as cheap as `sinf` with an FPU),
  `fixed::q16_round`, `from_q16`/`from_q30`, the fixed-point paths of ADR
  0032, and the integer raster. None of them is slower with an FPU.
- Rule 3 of ADR 0033 now applies: float `min`, `max` and comparisons in
  code that runs per frame go through `iced_core::float`.

## Consequences

- On FPU targets the renderer's conversions are a handful of instructions,
  and iced's layout uses native floats too.
- The riscv32imc build does not change: the `native` code is not linked.
- The host (x86_64 with SSE) now runs the `native` versions in the golden
  tests; the `soft` versions are covered by the unit tests and by the
  riscv32imc builds. The snapshots did not change.
- Users of RISC-V with `F`, Xtensa ESP32/ESP32-S3, or a custom
  `-C target-feature` must enable `fpu` to get it. Forgetting it is safe:
  the integer versions give the same results, a little slower.
- CI tests the `fpu` feature on the host and checks `thumbv7em-none-eabihf`,
  `aarch64-unknown-none` and `riscv32imafc-unknown-none-elf` (with `fpu`).
