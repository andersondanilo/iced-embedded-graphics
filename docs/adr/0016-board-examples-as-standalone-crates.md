# 16. Board examples as standalone crates

Date: 2026-12-15

## Status

Accepted

## Context

Running on real hardware (first: the ESP32-2424S012, an ESP32-C3 with a
round 240×240 GC9A01 display and a CST816D touch controller) needs a HAL
(`esp-hal`), a bootloader descriptor, a linker script, a target triple and
an flashing runner. Those settings live in `.cargo/config.toml` and in
chip-specific crate features. In the renderer's workspace they would leak
into every host build and test, and `cargo` only reads `.cargo/config.toml`
relative to the directory it is invoked from.

The same UI should be testable without the board.

## Decision

- Each board example is a **standalone crate** under `examples/<board>`, with
  its own `[workspace]` table, `Cargo.lock`, `.cargo/config.toml` (target,
  `-Tlinkall.x`, `espflash` runner) and `.gitignore`. The root workspace
  lists it in `exclude`.
- The UI lives in a separate `no_std` workspace crate (`examples/round-app`)
  that the firmware, the SDL simulator (`--bin round`) and host tests share.
- Board drivers come from the ecosystem when a good `embedded-hal` 1.0 one
  exists (`mipidsi` for the GC9A01). Tiny polled devices get a minimal
  in-tree driver (`cst816d.rs`, about 50 lines) instead of a dependency.
- Touch controllers are polled and converted to iced events with the
  crate's `TouchTracker`; display output uses `Renderer::present_damaged`.
- Only stable `esp-hal` APIs are used (no `unstable` feature); missing
  pieces such as a blocking delay are implemented locally.

## Consequences

- Host `cargo test`, clippy and the golden tests are unaffected by board
  crates and do not download HALs.
- Board crates must be built from their own directory
  (`cd examples/esp32-2424s012 && cargo build --release`) and have their own
  lock file to update.
- CI cannot flash; it can only build the firmware. Hardware checks (colors,
  rotation, touch mapping) are documented in each example's README.
