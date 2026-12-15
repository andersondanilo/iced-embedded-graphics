# 12. Use Conventional Commits

Date: 2026-12-15

## Status

Accepted

## Context

The history of this repository should be easy to scan, and it should be
possible to generate changelogs and pick semantic version bumps automatically
later (the upstream `iced_nostd_*` crates are already released with
release-please, which relies on commit messages). Free-form messages make both
hard.

## Decision

All commits follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```
<type>(<optional scope>): <summary in the imperative, lower case, no period>

<optional body: what and why>

<optional footers, e.g. BREAKING CHANGE: ...>
```

- **Types**: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`, `ci`,
  `chore`, `style`, `revert`.
- **Scopes** (optional, by area): `raster`, `quad`, `text`, `canvas`, `image`,
  `adr`, `examples`, `deps`.
- Breaking API changes use `!` after the type/scope (`feat(text)!: ...`) and/or
  a `BREAKING CHANGE:` footer.
- One logical change per commit; the tree builds and tests pass at every
  commit.

## Consequences

- The history reads as a changelog, and tools such as release-please or
  git-cliff can be adopted without rewriting history.
- Contributors (including agents) must pick a type and keep commits focused,
  which takes slightly more discipline.
