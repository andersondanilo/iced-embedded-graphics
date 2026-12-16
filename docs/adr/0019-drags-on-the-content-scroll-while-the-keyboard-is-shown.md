# 19. Drags on the content scroll while the keyboard is shown

Date: 2026-12-15

## Status

Accepted

Amends [ADR 0018](0018-on-screen-keyboard-as-event-synthesizing-wrapper.md).

## Context

With the keyboard up, little room is left for the content (106 px on a
240×240 round screen), so a form often has to scroll. `scrollable` scrolls
on touch drags, but `text_input` unfocuses on any finger press outside its
bounds, and the scrollable gives the press to its content first. Dragging
the form to scroll would unfocus the input and, with the usual
`on_focus_change` wiring, hide the keyboard.

## Decision

While the keyboard is shown, a finger press on the content is held back:

- If the finger lifts without moving 6 px or more, it was a tap: the press
  and the lift are delivered then, at their positions.
- Once it moves 6 px or more, it is a drag: each movement is sent to the
  content as `mouse::Event::WheelScrolled` with a pixel delta, with the
  cursor where the drag started. The scrollable under it scrolls by the
  finger's movement; `text_input` ignores wheel events and keeps the focus.
  The lift ends the drag and is not delivered.

Every synthesized event (taps replayed here and key presses from ADR 0018)
is delivered in its own `Shell`, merged back afterwards, so a widget that
captures the press (a button) still sees the release.

Mouse events and touches while the keyboard is hidden are unchanged.

## Consequences

- Forms taller than the space above the keyboard scroll by dragging,
  without closing the keyboard.
- Widgets in the content see touches only when the finger lifts: no pressed
  look while the finger is down, no long-press and no touch dragging
  (sliders, canvas drags) while the keyboard is shown.
- Scrolling has no momentum, as with the scrollable's own touch scrolling.
