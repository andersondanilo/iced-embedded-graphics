# 33. Rules for widgets on targets without an FPU

Date: 2026-12-19

## Status

Accepted

Amended by [ADR 0034](0034-native-floats-where-there-is-an-fpu.md): rule 3
now uses `iced_core::float`, available since iced-nostd 0.3.

Builds on [ADR 0005](0005-integer-coordinates-at-record-time.md),
[ADR 0031](0031-float-math-with-integers-when-recording.md),
[ADR 0032](0032-fixed-point-paths-and-cached-arcs.md) and iced-nostd's
ADR 0003 (cheaper frames without an FPU).

## Context

Three rounds of profiling took a redraw of the round thermostat from about
900 000 to 127 000 emulated instructions. Almost every saving came from the
same few mistakes, and each of them is easy to make again in a new widget,
because the code looks innocent and works:

- an `f32` operation is a software routine on the ESP32-C2/C3: about 45
  instructions for an addition or a multiplication, 50 for an integer to
  float conversion, 70 for `f32::min`/`f32::max`, and thousands for
  `libm` trigonometry, which works in emulated `f64`;
- the compiler adds its own: a float expression behind an `if` may be
  computed on both sides (ADR 0032), and a bit test for zero is turned back
  into a float comparison (iced-nostd ADR 0003);
- a widget is drawn again on every frame, even when only something else on
  the screen changed, so whatever `draw` computes is paid every time;
- `view` and `layout` run for every frame as well, and `view` runs for
  every batch of events.

Nothing in the type system or in the tests catches any of this: the
snapshots are the same, only slower.

## Decision

New widgets, and changes to the existing ones, follow these rules. They
apply to the widgets of this crate and to custom widgets written for it.

### 1. Geometry is fixed point from the widget to the display list

- Build shapes with `shape::Path` (`push_arc`, `push_circle`, `push_line`,
  `push_polygon`...). It keeps its vertices in Q16 and the renderer records
  them without floats. Do not compute vertices as `f32` points when a
  `Path` method can place them.
- Angles and directions come from `fixed::turns` and `shape::direction`
  (a table lookup). No `libm::sinf`, `cosf`, `acosf`, `sqrtf` or `atan2f`
  per vertex or per frame; they are fine once per interaction (the angle of
  a touch).
- Convert `f32` to integers with `convert::coord`, `convert::subpixel` and
  `fixed::*`, never with `libm::roundf` and a cast.
- Do not read `Path::points` while drawing: it builds the `f32` points.

### 2. What does not change is built once

- Whatever a widget draws that depends only on its bounds and its
  configuration (faces, rings, ticks, tracks, icons) is kept in the widget
  state in a `shape::Cache`, keyed by everything it is built from. An arc
  that changes with a value uses a `shape::ArcCache`.
- The key holds every input of the builder, and nothing else. A missing
  input shows a stale shape; an extra one (a color, a value that only
  moves a needle) rebuilds on every frame.
- Colors are applied when the path is filled, so they are not part of the
  key unless the shapes themselves depend on the style.
- Only what really moves (a needle, the hands of a clock) is built in
  `draw`, and it should be a handful of vertices.
- Gradient ramps and glyph lookups are cached by the renderer; do not
  rebuild them in the widget.

### 3. Float code is written for a compiler that does not know it is slow

- Comparisons, `min`, `max` and additions of values that are often zero
  (paddings, offsets) go through `iced_core::float` once the crate depends
  on a version of iced-nostd that has it. Until then, prefer comparing
  before computing over `f32::min`/`f32::max` in loops.
- A float computation that is usually skipped (a transformation that is
  usually the identity) lives in its own `#[inline(never)]` function, so
  the usual case does not pay for it.
- No float in a loop over pixels, rows or vertices. Convert the bounds
  once, then count in integers.
- No `f32` or `f64` formatting per frame (`{:.1}`): format integers
  (tenths, hundredths) instead.

### 4. Vectors know their size

- Reserve the vertices of a path and the items of a list before pushing
  (`Vec::with_capacity`, `reserve`), and reuse the buffers of the previous
  frame where a cache keeps them.
- Do not allocate in `draw` for something of a fixed, small size: use an
  array.

### 5. The widget tells iced the truth about its state

- A widget with a cache has a `tag` and a `state`; the cache is in a
  `RefCell`, because `draw` only gets a shared reference.
- `layout` depends only on the widget and its limits, and `draw` only on
  the widget, its state, the layout and the cursor: iced-nostd reuses the
  layout while the program does not change.
- A widget that animates asks for its next frame with
  `shell.request_redraw_at`, at the rate it needs, not on every frame.
- In applications, `view` depends only on the program, and builds only
  what is shown: the pages of a `tile_view` or `tab_view` that are off
  screen still cost a `view` and a layout each.

### 6. A new widget comes with its numbers

- The change that adds a widget, or a new kind of shape, says in its
  commit message how many instructions one redraw of it takes for
  `riscv32im`, taken like in ADR 0031, and what part of them are software
  float routines. More than a quarter in float routines, or a cost that
  does not go down on the second frame of a widget that did not change,
  means one of the rules above was missed.
- Reviews of widget changes check these rules like they check the gallery
  entry (ADR 0026).

## Consequences

- A new widget costs a little more to write: a state, a key, and a look at
  which of its parts move.
- The rules are checked by review and by measuring, not by the compiler.
  The emulator used for the measurements is not in the repository yet;
  until it is, rule 6 depends on whoever makes the change having one.
- Caches use RAM: a `Path` takes 8 bytes per vertex, so a full ring of
  radius 100 px is about 1 KB while its widget is on screen. A widget with
  many large static shapes should say so in its documentation.
- The rules do not apply to code that runs once per interaction or at
  startup; there, clarity wins.
- `chart` and the page dots of `tile_view` do not follow rule 2 yet.
