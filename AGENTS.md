# AGENTS.md

Instructions for humans and coding agents working on this repository.

## What this is

`iced_embedded_graphics` is a renderer for [iced-nostd](https://crates.io/crates/iced_nostd_core)
(a `no_std` + `alloc` fork of iced 0.14, published as `iced_nostd_*`) that draws
through [`embedded-graphics`](https://docs.rs/embedded-graphics). The main target
is the **ESP32-C2** (`riscv32imc-unknown-none-elf`).

The fork's sources live in `../iced-nostd` (see its README, section "Guide for
the future `embedded-graphics` renderer"), but this crate depends on the
**published** crates, not on paths (ADR 0002).

## Hard constraints

- `#![no_std]` + `alloc` in the library. `std` only in tests, examples and the
  optional `std` feature.
- No `unsafe` code (`unsafe_code = "deny"`). The only exception is the
  `image::allocate` call required by the fork's API (ADR 0010).
- No atomic compare-and-swap: no `Arc`, `OnceLock`, `LazyLock`, `spin`... Use
  `Rc`/`RefCell`.
- No FPU on the main target: keep `f32` out of per-pixel loops; convert to
  integers when recording primitives (ADR 0005). Use `libm`/`num-traits` for
  float math, not inherent `f32` methods (they need `std`). Targets with an
  FPU get float instructions through `iced_core::float::uses_fpu()` and the
  `fpu` feature (ADR 0034): a new float fast path is chosen with it, and the
  integer version stays the reference, tested against the float one.
- New or changed widgets follow the rules of ADR 0033: fixed-point geometry
  through `shape::Path`, static shapes cached in the widget state
  (`shape::Cache`, `shape::ArcCache`), no trigonometry or float formatting per
  frame, vectors with a known size, and an instruction count in the commit.
- RAM is tiny (~272 KB): no full framebuffers inside the library; the caller
  supplies the strip buffer (ADR 0003).
- Every public item is documented (`missing_docs = "deny"`).

## Commands

```sh
cargo test --features canvas,image          # unit + golden image tests (host)
cargo test --features canvas,image,fpu      # the same with the FPU forced on
BLESS=1 cargo test --features canvas --test golden --test gallery  # regenerate tests/snapshots/*.png
cargo clippy --all-targets --features canvas,image
cargo clippy -p simulator
cargo fmt --check
cargo run -p simulator                       # SDL desktop demo (needs SDL2)
cargo run -p simulator --bin round           # the round 240x240 UI, mouse as touch
cargo run -p simulator --bin round -- --app wifi  # the round on-screen keyboard and tasks
cargo run -p simulator --bin round -- --app extra-widgets  # arc, gauge, roller, chart, clock, list, spinbox, toast, calendar...
cargo test -p round-app                      # drives the round UI with touch events
(cd examples/esp32-2424s012 && cargo build --release)  # ESP32-2424S012 firmware
cargo run -p fontgen                         # regenerate src/text/fonts/*.egf
cargo run -p fontgen -- --font F.ttf --size 48 --chars "0123456789" --out f.egf  # a subset
cargo check --target riscv32imc-unknown-none-elf --features canvas,image
cargo check --target thumbv7em-none-eabihf --features canvas,image  # an FPU target
cargo build -p riscv-smoke --release --target riscv32imc-unknown-none-elf
tools/size-budget.py target/riscv32imc-unknown-none-elf/release/riscv-smoke --text 145000 --rodata 192000
```

Examples and `tools/fontgen` are not default workspace members: build them
with `-p`. Board firmware (`examples/esp32-2424s012`) is a standalone crate
excluded from the workspace (ADR 0016): build it from its own directory. The bundled fonts are Fira Sans (SIL OFL 1.1); keep `OFL.txt` next
to the TTFs and the generated `.egf` files.
`riscv-smoke` only builds for `riscv32imc-unknown-none-elf`. CI checks its
flash size, and the firmware's, against budgets in `.github/workflows/ci.yml`:
raise them on purpose, in the change that needs it.

Before changing golden snapshots, look at the generated PNGs and make sure the
change is intended.

Every widget has a code sample and a golden snapshot in the README's
**Widget gallery** (ADR 0026): a new widget, or a change to how one looks or
is used, updates its gallery entry in the same change. The scenes live in
`tests/gallery.rs`, and a test checks that the README shows exactly their
code (ADR 0028).

### Working against a local iced-nostd checkout

Add this to the workspace `Cargo.toml` temporarily (do not commit it; for
the board firmware, add it to `examples/esp32-2424s012/Cargo.toml` with
`../../../iced-nostd` paths):

```toml
[patch.crates-io]
iced_nostd_core = { path = "../iced-nostd/core" }
iced_nostd_graphics = { path = "../iced-nostd/graphics" }
iced_nostd_widget = { path = "../iced-nostd/widget" }
iced_nostd_runtime = { path = "../iced-nostd/runtime" }
```

## Commits

Use **Conventional Commits** (ADR 0012): `type(scope): summary`.

- Types: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`,
  `chore`, `style`, `revert`.
- Scopes: `raster`, `quad`, `text`, `canvas`, `image`, `fonts`, `input`,
  `extra-widgets`, `adr`, `examples`, `deps`.
- Breaking changes: `feat(text)!: ...` and/or a `BREAKING CHANGE:` footer.
- One logical change per commit; build and tests pass at every commit.

Example: `feat(text): wrap paragraphs at word boundaries`

## Releases

Releases are automated with release-please (`.github/workflows/release.yml`):
every push to `master` updates a release PR with the next version (from the
Conventional Commits) and `CHANGELOG.md`. Merging it tags the release,
creates the GitHub release and publishes the crate to crates.io from the
`Production` environment (secret `CRATES_IO_TOKEN`). Do not bump the version
in `Cargo.toml` by hand; keep its `# x-release-please-version` marker.

## Architecture decisions

Decisions are recorded as Nygard-style ADRs in [`docs/adr/`](docs/adr/) (ADR
0001). Read the relevant ADRs before changing the design. When you make an
architecturally significant decision, add a new ADR (next free number;
supersede instead of rewriting accepted ones) and add it to this index.

| # | Decision | Status |
|---|---|---|
| [0001](docs/adr/0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](docs/adr/0002-separate-crate-depending-on-published-iced-nostd-crates.md) | Separate crate depending on the published iced-nostd crates | Accepted |
| [0003](docs/adr/0003-display-list-with-strip-presentation.md) | Display list with strip presentation | Accepted |
| [0004](docs/adr/0004-generic-pixel-color-and-alpha-blending.md) | Generic pixel color and alpha blending | Accepted |
| [0005](docs/adr/0005-integer-coordinates-at-record-time.md) | Integer coordinates at record time | Accepted, extended by 0031 |
| [0006](docs/adr/0006-monofont-text-and-static-font-provider.md) | MonoFont text and a static font provider | Accepted, amended by 0014 |
| [0007](docs/adr/0007-vector-icons-instead-of-icon-font.md) | Vector icons instead of an icon font | Accepted, amended by 0013 |
| [0008](docs/adr/0008-no-text-editor-in-v1.md) | No text editor in the first version | Accepted |
| [0009](docs/adr/0009-canvas-via-lyon-flattening-and-scanline-fill.md) | Canvas via lyon flattening and scanline fill | Accepted, amended by 0013 |
| [0010](docs/adr/0010-image-formats-raw-bmp-qoi.md) | Image formats: raw, BMP and QOI | Accepted, amended by 0029 |
| [0011](docs/adr/0011-unsupported-features-shadows-gradients-rotation.md) | Unsupported features: shadows, gradients, rotation, anti-aliasing, damage tracking | Accepted, anti-aliasing superseded by 0013, damage tracking by 0015, quad gradients by 0021 |
| [0012](docs/adr/0012-use-conventional-commits.md) | Use Conventional Commits | Accepted |
| [0013](docs/adr/0013-antialiased-geometry.md) | Anti-aliased geometry | Accepted |
| [0014](docs/adr/0014-antialiased-proportional-default-font.md) | Anti-aliased proportional default font | Accepted |
| [0015](docs/adr/0015-damage-tracking-with-strip-fingerprints.md) | Damage tracking with strip fingerprints | Accepted, amended by 0017 and 0027 |
| [0016](docs/adr/0016-board-examples-as-standalone-crates.md) | Board examples as standalone crates | Accepted |
| [0017](docs/adr/0017-per-strip-polygon-fingerprints.md) | Per-strip polygon fingerprints | Accepted, amended by 0027 |
| [0018](docs/adr/0018-on-screen-keyboard-as-event-synthesizing-wrapper.md) | On-screen keyboard as an event-synthesizing wrapper | Accepted, amended by 0019 and 0025 |
| [0019](docs/adr/0019-drags-on-the-content-scroll-while-the-keyboard-is-shown.md) | Drags on the content scroll while the keyboard is shown | Accepted, extended by 0020, amended by 0035 |
| [0020](docs/adr/0020-opt-in-drag-to-scroll-with-the-keyboard-hidden.md) | Opt-in drag to scroll with the keyboard hidden | Accepted, amended by 0035 |
| [0021](docs/adr/0021-linear-gradients-for-quad-backgrounds.md) | Linear gradients for quad backgrounds | Accepted, amended by 0022 |
| [0022](docs/adr/0022-ordered-dithering-for-gradients.md) | Ordered dithering for gradients | Accepted |
| [0023](docs/adr/0023-tasks-and-subscriptions-from-iced-nostd.md) | Tasks and subscriptions from iced-nostd | Accepted |
| [0024](docs/adr/0024-extra-widgets-drawn-with-a-shape-renderer.md) | Extra widgets drawn with a shape renderer | Accepted, amended by 0025 and 0030 |
| [0025](docs/adr/0025-keyboard-among-the-extra-widgets.md) | The keyboard among the extra widgets | Accepted |
| [0026](docs/adr/0026-every-widget-in-the-readme-widget-gallery.md) | Every widget in the README widget gallery | Accepted, amended by 0028 |
| [0027](docs/adr/0027-damage-tracking-by-columns.md) | Damage tracking by columns | Accepted |
| [0028](docs/adr/0028-readme-gallery-checked-by-tests.md) | README gallery checked by tests | Accepted |
| [0029](docs/adr/0029-resumable-qoi-decoding-across-strips.md) | Resumable QOI decoding across strips | Accepted |
| [0030](docs/adr/0030-more-extra-widgets.md) | More extra widgets | Accepted |
| [0031](docs/adr/0031-float-math-with-integers-when-recording.md) | Float math with integers when recording | Accepted, extended by 0032, amended by 0034 |
| [0032](docs/adr/0032-fixed-point-paths-and-cached-arcs.md) | Fixed-point paths and cached arcs | Accepted |
| [0033](docs/adr/0033-rules-for-widgets-on-targets-without-an-fpu.md) | Rules for widgets on targets without an FPU | Accepted, amended by 0034 |
| [0034](docs/adr/0034-native-floats-where-there-is-an-fpu.md) | Native floats where there is an FPU | Accepted |
| [0035](docs/adr/0035-sideways-drags-leave-the-keyboard.md) | Sideways drags leave the keyboard | Accepted |
