# 24. Extra widgets drawn with a shape renderer

Date: 2026-12-16

## Status

Accepted

## Context

iced-nostd brings most of the basic widgets LVGL has (button, slider,
progress bar, toggler, checkbox, radio, pick list, table, text input). It
lacks the widgets that embedded and round UIs rely on: an arc control, a
gauge with a needle, LEDs, a busy spinner, a roller (scroll wheel picker)
and a chart.

Arcs, circles and needles need filled polygons. The only public way to draw
them was the `canvas` widget, which needs the `canvas` feature (lyon) and an
application-side `canvas::Program`. The round thermostat example builds its
gauge that way, with vertices at fixed angles so damage tracking only
resends the strips around the end of the arc (ADR 0017).

## Decision

- Add a public `extra_widgets` module (not feature gated) with the widgets
  `arc`, `gauge`, `led`, `spinner`, `roller` and `chart`. The name sets
  them apart from the `widget` re-export of `iced_widget`.
- The widgets draw through a small trait,
  `extra_widgets::Renderer: iced_core::Renderer`, with a single method,
  `fill_path(&Path, Color)`. `Path` is a list of closed contours in logical
  `f32` coordinates, filled with the non-zero rule; it has builders for
  arcs (bands with round or butt caps), circles, lines and polylines. The
  crate's `Renderer` records a `Primitive::Polygon`, as the canvas does,
  and the canvas and the paths share the conversion to fixed point.
- Arcs and circles put their vertices on a **grid of absolute angles**
  (multiples of a step derived from the radius, so chords stay within
  0.15 px of the circle) plus the exact ends. When an arc's value changes,
  or a spinner turns by whole steps, only the vertices near the ends move,
  and per-strip polygon fingerprints keep the other strips clean.
- Each contour is oriented the same way when it is added, so overlapping
  contours (an arc and its round caps, the segments of a polyline) fill
  once with the non-zero rule.
- The spinner animates from `window::Event::RedrawRequested(now)`: it
  derives its angle from the time since its first frame, rounded to the
  angle grid, and asks for the next redraw at the instant the rounded
  angle changes. It needs no global clock and no subscription.
- The widgets follow the style pattern of iced widgets and the keyboard: a
  `Style`, a `Catalog` trait with a default class for `iced_widget::Theme`,
  and a `style` builder method.

## Consequences

- Applications get LVGL-style widgets without enabling `canvas`, and the
  ESP32 firmware does not link lyon for them.
- Custom widgets in applications can implement their own shapes with
  `extra_widgets::Renderer` and `Path`.
- The widgets only work with renderers that implement the trait: this
  crate's `Renderer` does; other iced renderers do not.
- A gauge needle and a chart line move all their vertices when their
  values change; they still only damage the strips they cross.
- The roller snaps to the nearest option when the finger lifts, without
  animation, and does not wrap around.
