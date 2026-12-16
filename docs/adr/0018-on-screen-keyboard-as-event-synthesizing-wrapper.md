# 18. On-screen keyboard as an event-synthesizing wrapper

Date: 2026-12-15

## Status

Accepted. Touches on the content while the keyboard is shown are amended by
[ADR 0019](0019-drags-on-the-content-scroll-while-the-keyboard-is-shown.md).

## Context

The target boards have a touch screen and no keyboard, so `text_input`
cannot be typed into. We want a keyboard at the bottom of the screen that
works on rectangular and round (240×240 GC9A01) displays.

`text_input` already edits from `keyboard::Event::KeyPressed`: it inserts
the event's `text` and handles `Backspace`, `Enter` (submit) and `Escape`
(unfocus). But it unfocuses itself on any press outside its bounds, so a
keyboard placed next to it as a sibling widget would steal the focus on
every tap. The runtime `Instance` runs no tasks, so the keyboard cannot
refocus the input after the fact either.

## Decision

- The keyboard is a widget that **wraps the content** of the screen
  (`keyboard(content)`). When visible, it lays the content out above itself
  and keeps touches and clicks on its own area from reaching the content.
- A tap on a key is turned into a `KeyPressed`/`KeyReleased` pair (with an
  unidentified physical key and no modifiers) given to the content. The
  focused `text_input` handles it; there is no text model in the keyboard.
- Keys fire on release over the same key; sliding off cancels.
- **The application decides visibility** (`visible(bool)`). To show the
  keyboard while an input is focused, `on_focus_change(fn(bool) ->
  Message)` reports changes, found with a focusable operation run on the
  content after taps, key events and new frames (the last catches focus
  set with `Instance::operate`). A tap on a focused input while the
  keyboard is hidden reports `true` again, so it can be shown back.
- Pages: letters, digits and symbols, accented Latin-1 letters. Shift taps
  cycle off → once → locked. Double-tap, long-press and key repeat are not
  used: they need a clock, and `Instant::now` is only as good as what the
  firmware feeds it.
- Layout is computed in whole pixels. On a round screen the circle is
  inscribed in the wrapper's bounds; each row is the chord of the circle at
  the row edge farthest from the centre, so every key corner is inside the
  circle, and the bottom 15% of the diameter is left empty.
- Labels use the default font; shift, backspace, enter and hide are drawn
  as vector icons of the `ICON_FONT` (ADR 0007).

## Consequences

- `text_input` works unchanged on touch screens, with its cursor, selection
  and secure mode.
- The keyboard must wrap the whole screen to place itself at the bottom
  and, on round screens, to know the circle.
- A focus change made by an operation is reported one frame later.
- The keyboard can only type Latin-1 (the bundled fonts' charset).
- Other widgets that react to key events (none in the fork besides
  `text_input` and `text_editor`) receive the synthesized events too.
