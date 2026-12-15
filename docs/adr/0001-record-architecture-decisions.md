# 1. Record architecture decisions

Date: 2026-12-15

## Status

Accepted

## Context

`iced_embedded_graphics` is a renderer for the `no_std` fork of iced
(`iced_nostd_*`) on top of `embedded-graphics`. Many of its design choices are
driven by constraints that are not visible in the code (the ESP32-C2 has no FPU,
no atomic compare-and-swap and ~272 KB of SRAM). Contributors, human or agent,
need to know why the code is shaped the way it is before changing it.

## Decision

We will use Architecture Decision Records, as described by Michael Nygard in
[Documenting Architecture Decisions](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions).

- ADRs live in `docs/adr/`, named `NNNN-title-in-kebab-case.md`, numbered
  sequentially and never renumbered.
- Each ADR has the sections **Title**, **Date**, **Status**, **Context**,
  **Decision** and **Consequences**.
- Status is one of `Proposed`, `Accepted`, `Deprecated` or
  `Superseded by [N](NNNN-....md)`. An accepted ADR is not rewritten; a new ADR
  supersedes it, and the old one's status is updated to point to the new one.
- `AGENTS.md` keeps an index of all ADRs.

## Consequences

- The reasoning behind significant decisions is kept next to the code and
  reviewed with it.
- Every architecturally significant change needs a new ADR (or a superseding
  one), and an update to the index in `AGENTS.md`.
