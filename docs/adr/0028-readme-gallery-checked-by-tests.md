# 28. README gallery checked by tests

Date: 2026-12-16

## Status

Accepted

Amends [ADR 0026](0026-every-widget-in-the-readme-widget-gallery.md).

## Context

ADR 0026 asks that the README's widget gallery show, for each widget, the
code of the golden scene behind its screenshot, and that the code compile.
Nothing checked it: the samples were `rust,ignore` blocks copied by hand
from `tests/golden.rs` with different message names, and they had to be
compiled by hand to be trusted.

ADR 0026 also says the README's relative image links do not show on
crates.io. They do: crates.io resolves them against the repository
(`https://github.com/<repository>/raw/HEAD/<path>`).

## Decision

- The gallery scenes live in `tests/gallery.rs`. The code of each scene,
  between a `gallery: <name>` comment and an `end` comment, is exactly the
  code the README shows; constants (colors, data) and message types are
  defined outside of it.
- A test, `readme_shows_the_code_of_the_scenes`, reads the README's widget
  gallery and checks that its code blocks are the code of the scenes, in
  order, ignoring whitespace. The scenes compile, and render the snapshots
  the README shows.
- `tests/golden.rs` keeps the scenes that are not in the gallery (text
  layout, scrolling, canvas, gradients). Both share `tests/common`.
- The README keeps relative image links.

## Consequences

- Changing a widget's scene without its README entry, or the other way
  around, fails the tests; the samples always compile and match the
  pictures.
- README samples are complete code (imports, spacing, padding), not
  sketches. Explanations go in the text around them.
- The gallery tests do not need the `canvas` feature.
