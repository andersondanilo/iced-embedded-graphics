# 26. Every widget in the README widget gallery

Date: 2026-12-16

## Status

Accepted

## Context

The crate adds widgets that iced does not have (ADR 0024, ADR 0025) and
draws iced's own widgets with its own renderer. People choosing a UI crate
for a microcontroller want to see what each widget looks like and how much
code it takes before they flash anything. The README has a "Widget gallery"
section with a code sample and a screenshot for each widget; without a rule,
new widgets would be added without them and the gallery would drift from
the code.

## Decision

- Every widget the crate provides, and every group of iced widgets it draws,
  has an entry in the README's **Widget gallery** with a code sample and a
  screenshot.
- The screenshot is a golden snapshot from `tests/golden.rs`
  (`tests/snapshots/*.png`), and the code sample is the code of that test
  scene, with the test's placeholder messages replaced by realistic ones. The
  golden test keeps the picture current; matching code keeps the sample
  honest.
- Code samples must compile as written, apart from the application's own
  names (messages, constants, data).
- A widget's entry shows its main variants (modes, styles, sizes) and, when
  its look depends on them, both themes or an animation frame.
- Adding a widget, or changing how one looks or is used, updates its gallery
  entry in the same change. Changing a snapshot means checking the gallery
  still describes it.

## Consequences

- Each new widget needs a golden scene, a snapshot and a README entry, not
  only unit tests.
- The README shows what the crate draws today, since its images are the
  snapshots the tests compare against.
- The README links images by relative path, so they show on GitHub but not
  on crates.io.
