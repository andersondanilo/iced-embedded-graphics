# 32. Fixed-point paths and cached arcs

Date: 2026-12-19

## Status

Accepted

Extends [ADR 0031](0031-float-math-with-integers-when-recording.md).

## Context

After ADR 0031 and the layout work in iced-nostd (its ADR 0003), an
instruction count of one redraw of the round thermostat for `riscv32im`
showed 240 000 instructions, 130 000 of them drawing the `arc`:

- `shape::Path` computed its vertices in fixed point, converted each one to
  the `f32` points it stored (`__floatsisf`, about 50 instructions per
  coordinate), and `fill_path` converted them back to integers;
- `Transform::apply` multiplied and added every coordinate even without a
  transformation: inlined, the compiler computed both sides of
  `if identity` and picked one, and each operation is a software routine
  (about 880 of them per frame);
- the track and the indicator were built again on every frame, although the
  track never changes and the indicator only changes with the value;
- the vectors of a path grew as vertices were pushed.

## Decision

- `shape::Path` keeps its vertices in Q16. `Path::points` builds the `f32`
  points when asked (once, in a `OnceCell`), so the public API is the same.
  Polygons and lines given as points are converted when they are added.
- `Renderer::fill_polygon_q16` records those vertices with integer rounding
  (`fixed::q16_round`) when there is no transformation, and falls back to
  the `f32` path otherwise.
- The arithmetic of `Transform::apply` is in a function that is never
  inlined, so the identity case does none.
- `shape::ArcCache` keeps the path of the last arc with its parameters; the
  `arc` widget has one for the track and one for the indicator in its
  state, and only builds a path again when its parameters change. The
  buffers of the old path are reused. The `spinner` does the same for its
  ring and its arc.
- `shape::Cache<K, V>` keeps the last value built for a key. The widgets
  keep in their state what does not move, keyed by where they are and how
  they are configured: the face, sections, ticks and hub of the `gauge`;
  the face, border, ticks and hub of the `clock`; the circles of the `led`;
  the shapes of the `battery`, `wifi` and `signal` indicators (keyed by
  their style and level too). Needles and hands are still built per frame:
  they are four vertices each.
- These widgets have a state now (`gauge`, `clock`, `led` and the
  indicators had none). The caches are in a `RefCell`, because `draw` only
  gets a shared reference to the state.
- Paths reserve their vertices up front.

## Consequences

- Instructions per frame of the round thermostat, without presenting, with
  iced-nostd at its ADR 0003:

  | Frame | Before | After |
  |---|---|---|
  | Redraw with nothing new | 240 000 | 127 000 |
  | Finger dragging the gauge | 289 000 | 188 000 |
  | Redraw after a timer tick | 262 000 | 149 000 |

- The golden snapshots do not change. Up to 256 px a Q16 coordinate was
  exact as an `f32`, so the vertices are the same; beyond that they are now
  slightly more precise.
- `Path` holds a `OnceCell` now, so it is no longer `Sync`; comparing two
  paths compares their vertices.
- A frame of the extra widgets tour (arc, gauge, LED, spinner...) goes
  from 267 000 to 246 000 instructions; more than half of what is left is
  the application building and laying out every page of its `tile_view`.
- The `chart` and the dots of the `tile_view` still build their paths on
  every frame.
- A widget drawn with a `Tree` that was not made for it (a custom widget
  drawing a `gauge` it did not declare as a child) panics on the missing
  state, like any stateful iced widget.
- What is left of the arc is the indicator while it is dragged, the knob,
  and the search for the number of vertices of a circle
  (`shape::divisions`, 9 cosines per call).
