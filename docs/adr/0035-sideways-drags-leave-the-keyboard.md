# 35. Sideways drags leave the keyboard

Date: 2026-12-20

## Status

Accepted

Amends [ADR 0019](0019-drags-on-the-content-scroll-while-the-keyboard-is-shown.md)
and [ADR 0020](0020-opt-in-drag-to-scroll-with-the-keyboard-hidden.md).

## Context

A `tile_view` swipes only if the page does not capture the finger's moves.
The keyboard's tap-or-drag handling (ADRs 0019 and 0020) captured every
touch event on the content, so a page that is a drag-to-scroll keyboard
around a vertical `scrollable` (the Wi-Fi page of the mini dashboard) could
not be swiped away.

## Decision

- Moves under the drag threshold are held back but not captured.
- At the threshold the axis is chosen. A mostly vertical drag scrolls, as
  before. A mostly horizontal one is offered to the content as a horizontal
  scroll; if a scrollable moved sideways it keeps the drag, otherwise the
  keyboard gives up the touch without capturing it, and the parent can swipe.
  A scrollable's own capture is not enough to tell (it captures its first
  scroll even without moving), so its horizontal offset is compared.

## Consequences

- A `tile_view` around a drag-to-scroll keyboard swipes sideways and the
  content still scrolls vertically.
- A horizontal drag on content that does not scroll sideways no longer does
  anything inside the keyboard.
