# 0001 — Repository rules follow the module repositories

**Date:** 2026-12-19 · **Decided by:** specification author (technical, FLU-11.1)

## Context

`ornis` was empty. The module repositories (Accipiter, Ceyx, Menura, Mergus) already share one
practice: an `AGENTS.md` with mandatory rules, a specification scope that only specification
branches may change, denied commands in `.claude/settings.json`, one issue per implementation
session, review by the specification author, merge only by the maintainer, English only.

## Decision

- `ornis` copies that practice, closest to Accipiter and Ceyx: rule identifiers
  `PREFIX-section.number`, the same file template, the same branch and commit rules, the same
  denied commands.
- Differences, because `ornis` is an integrator:
  - It never writes in a module's repository. Requests are English texts in `spec/requests/`
    that the maintainer carries (FLU-8.1).
  - The maintainer configures GitHub in the web pages, from a written list, never with a script,
    because he works from a phone without a terminal (FLU-9.1).
  - Programs are in Rust, as the modules, so that one reviewer reads all of them; CI scripts in
    Python with the standard library only (ENG-1.1).
  - Codes have the form `ORN_<AREA>_<NAME>` (CNV-3.2).

## Consequences

A reviewer or implementer who knows one module repository works here without learning a new
process. The scope check and the denied commands must be delivered before the first
implementation issue.
