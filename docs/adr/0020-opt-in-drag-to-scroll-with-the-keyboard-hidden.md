# 20. Opt-in drag to scroll with the keyboard hidden

Date: 2026-12-15

## Status

Accepted

Extends [ADR 0019](0019-drags-on-the-content-scroll-while-the-keyboard-is-shown.md).

## Context

`scrollable` only scrolls on a touch drag if no child captured the finger
press. Buttons capture it, so a list of buttons (e.g. nearby Wi-Fi
networks) can only be scrolled by starting the drag between them, which on
a small touch screen is nearly impossible. ADR 0019 already tells taps from
drags while the keyboard is shown, which avoids the problem there.

## Decision

`Keyboard::drag_to_scroll(true)` applies the tap-or-drag handling of ADR
0019 to touches on the content while the keyboard is hidden as well. It is
off by default.

A replayed tap counts as a tap for `on_focus_change`, so tapping an input
that is already focused shows a hidden keyboard again, as a direct tap does.

## Consequences

- Screens with lists of buttons scroll from anywhere.
- With the option on, widgets in the content only see taps, delivered when
  the finger lifts: sliders, togglers dragged by the finger and canvas drags
  (the round thermostat's gauge) do not work, so it stays opt-in.
