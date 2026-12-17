# 30. More extra widgets

Date: 2026-12-17

## Status

Accepted

Amends [ADR 0024](0024-extra-widgets-drawn-with-a-shape-renderer.md).

## Context

ADR 0024 added the arc, gauge, LED, spinner, roller and chart. The module
has grown since: the bar, button matrix, message box and tile view came
without an ADR, and the roller now animates and wraps around, which ADR 0024
says it does not. Compared with LVGL's widget set, several widgets that a
small touch screen needs were still missing: a way to enter a number, tabs,
lists, a calendar, status icons, a clock, a straight scale and a
notification.

## Decision

Add `spinbox`, `tab_view`, `list`, `calendar`, `toast`, `scale`, `clock`
and the status icons `battery`, `wifi` and `signal`, all in
`extra_widgets` with the conventions of ADR 0024, ADR 0026 and ADR 0028
(a style catalog, a gallery entry, no Cargo feature). Widgets that draw only
quads and text (`spinbox`, `tab_view`, `list`, `calendar`, `toast`,
`scale`) work with any iced text renderer; those that need curves
(`clock`, the status icons) use the shape renderer.

Four choices apply to several of them:

- **The application owns the time and the date.** The `clock` and the
  `calendar` show what they are given: the crate has no real-time clock and
  the target may not have one. The `calendar` has its own small `Date` type,
  computed with integers (the proleptic Gregorian calendar), instead of
  depending on a date crate. Widgets that are timed by the runtime, not by
  the wall clock (the `toast`, the repeat of the `spinbox`), count from the
  `RedrawRequested` events and `request_redraw_at`, like the `spinner`, and
  need no subscription.
- **Taps are decided on release, and do not capture the press.** A `list`
  row and a `calendar` day send their message when the finger lifts within 8
  pixels of where it went down, on the same row or day, and leave the press
  for the widgets around them. A drag on them therefore scrolls the
  `scrollable` they are in or swipes the `tile_view` they are a page of,
  which a list of `button`s cannot do (ADR 0020). Widgets that are not in
  scrolled content (the `spinbox` buttons, the tabs) act like the button
  matrix: they take the press.
- **Composition where it is enough.** The `toast` and the `tab_view`, like
  the message box, are made of iced widgets plus a small private widget (a
  timer wrapper, a tab bar), not new layout code. `tab_view` is the
  `tile_view` with its dots off under a tab bar; the tile view gets a
  `swipe(false)` option for tabs that must change only on a tap.
- **No animation that costs redraws for little gain.** The `toast` does not
  fade, and the `clock` does not move its hands between seconds: on SPI
  displays every frame is data to send.

## Consequences

- The module has 21 widgets; ADR 0024's list is out of date, and this ADR
  is the current list with the keyboard (ADR 0025).
- `list` and `calendar` rows are not buttons: they have no pressed look
  until the finger moves, and no focus. Applications that need a
  `button` in a row put it in the `icon` slot.
- A `toast` outside a `stack` over the whole screen is not laid out
  correctly. Its docs say so, as the message box's do.
- Applications show the time by updating the `clock` from a subscription
  (ADR 0023); with a second hand that redraws the strips the hands cross once
  a second.
- Not done, and open for another ADR: a text area (ADR 0008), a QR code
  (removed from the fork), a menu with sub-pages, a color picker and a
  range slider with two knobs.
