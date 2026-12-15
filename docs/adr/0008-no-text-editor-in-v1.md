# 8. No text editor in the first version

Date: 2026-12-15

## Status

Accepted

## Context

iced's `text::Renderer` requires an `Editor` type for the multi-line
`text_editor` widget: a full editing model (cursor movement, selection,
word motions, scrolling, highlighting). The fork implements
`text::Editor for ()` as a null editor. Multi-line text editing is rare on
small embedded touch screens, and a correct editor is a large amount of code
and flash.

## Decision

`type Editor = ()` and `fill_editor` draws nothing. `text_input` (single
line) is fully supported through `Paragraph`.

## Consequences

- `text_editor` compiles and lays out, but shows nothing and does not edit.
- A monospaced editor can be added later as its own type without changing
  the rest of the renderer; that change needs a new ADR superseding this
  one.
