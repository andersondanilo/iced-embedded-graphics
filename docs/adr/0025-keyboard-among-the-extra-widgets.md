# 25. The keyboard among the extra widgets

Date: 2026-12-16

## Status

Accepted

Amends [ADR 0018](0018-on-screen-keyboard-as-event-synthesizing-wrapper.md)
and [ADR 0024](0024-extra-widgets-drawn-with-a-shape-renderer.md).

## Context

The on-screen keyboard (ADR 0018) was the crate's only widget and lived in a
top-level `keyboard` module. ADR 0024 added `extra_widgets` for the widgets
iced does not have. Two places for this crate's widgets make them harder
to find, and LVGL lists its keyboard among its widgets too.

## Decision

- Move the module to `extra_widgets::keyboard`, and re-export `Keyboard`
  and `keyboard` from `extra_widgets` like the other widgets.
- Do not keep the old path: the crate is before 1.0 and the release notes
  record the breaking change.
- The keyboard keeps working with any iced text renderer; it does not need
  `extra_widgets::Renderer`.

## Consequences

- Applications change `iced_embedded_graphics::keyboard::...` to
  `iced_embedded_graphics::extra_widgets::keyboard::...`.
- Every widget of the crate is under `extra_widgets`.
