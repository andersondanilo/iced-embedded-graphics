# 2. Separate crate depending on the published iced-nostd crates

Date: 2026-12-15

## Status

Accepted

## Context

The `no_std` fork of iced lives in its own repository (`iced-nostd`) and is
published on crates.io as `iced_nostd_core`, `iced_nostd_graphics`,
`iced_nostd_widget` and `iced_nostd_runtime` (0.1). Each published crate keeps
the upstream library name (`iced_core`, `iced_graphics`, ...), so code written
against it looks like upstream iced.

The renderer could live inside the fork's workspace, or here depending on the
fork through `path` dependencies, or here depending on the published crates.
Path dependencies tie this repository to a particular directory layout and
cannot be published to crates.io.

## Decision

- The renderer is a separate crate, `iced_embedded_graphics`, in its own
  repository and workspace.
- It depends on the **published** `iced_nostd_*` crates (version `0.1`,
  `default-features = false`), renamed back to their library names in
  `[workspace.dependencies]`, e.g.
  `iced_core = { package = "iced_nostd_core", version = "0.1", default-features = false }`.
- To develop against an unreleased fork, contributors add a local
  `[patch.crates-io]` section pointing to `../iced-nostd/*` and do not commit it
  (documented in `AGENTS.md`).
- The crate re-exports `iced_core`, `iced_widget`, `iced_runtime` (and
  `iced_graphics` with the `canvas` feature), so applications need a single
  dependency.
- Features mirror the widget features: `canvas`, `image` and `std`.

## Consequences

- The renderer can be published and versioned independently, and CI does not
  need the fork's sources.
- Changes that need both repositories require a fork release first (or a
  temporary `[patch]`), which slows cross-cutting changes slightly.
- The renderer's semver is coupled to the fork's: a breaking `iced_nostd_*`
  release means a breaking release here, since types are re-exported.
