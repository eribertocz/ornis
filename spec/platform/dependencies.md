# Dependencies of the platform

## Purpose

One table of what each module needs from another, for which version and by when, kept by
`ornis` as the integrator, so that every module sees when others are waiting for it
[Maintainer, decision 44]. It covers the five modules, Nucifraga included, and `ornis` itself.

## Depends on

[`compatibility-table.md`](compatibility-table.md), [`open-requests.md`](open-requests.md),
[`../roadmap.md`](../roadmap.md) (RDM-2).

## DEP-1 The table

- **DEP-1.1.** **One source.** The table is the file [`dependencies.json`](dependencies.json),
  valid against
  [`../contracts/schemas/dependencies-1.schema.json`](../contracts/schemas/dependencies-1.schema.json).
  Only the specification author of `ornis` changes it, by a specification pull request.
- **DEP-1.2.** **One row per need:** the module and version that needs (`needer`), the module and
  version needed and what in it (`needs`), the date it is needed by, and what the needed module
  has promised: a version, a date, or nothing yet.
- **DEP-1.3.** **Each module owns its own needs.** Every module keeps, in its own roadmap, what it
  needs from its neighbors, as `ornis` does in RDM-1. The rows where a module is the needer are
  copied from that module's published roadmap or its answers; `ornis` never decides what
  another module needs, it only gathers the needs into one view and computes the lights.
- **DEP-1.4.** **Where the dates come from.** A promised version or date is written only from the
  needed module's published roadmap or its answer on a request issue, with the address of that
  source; a released version only from its published release (RDM-2.6). `needed_by` is the target
  date of the needer's version; when the needer has none yet, it is an estimate, marked as such.
- **DEP-1.5.** The table is read again, and corrected, at every sweep of the specification author
  (FLU-12.2) and at the start of every version (RDM-2.2).

## DEP-2 The light of a row

- **DEP-2.1.** Each row has one light, computed from the table and the date of the day:

| Light | When |
|---|---|
| Green | The needed version is released; or it is promised for a date at least 21 days before `needed_by` [Default] |
| Yellow | Not released, and promised for a date less than 21 days before `needed_by`; or `needed_by` is less than 21 days away |
| Red | Promised for a date after `needed_by`; or no promised date while `needed_by` is less than 60 days away [Default] |
| White | `needed_by` is not known yet |

- **DEP-2.2.** A row whose light would be both yellow and red is red.

## DEP-3 The board and the warnings

- **DEP-3.1.** **The board.** One issue of this repository, titled `Platform dependencies` and
  pinned by the maintainer, shows the table with its lights, grouped by the module that must act.
  Nobody writes in it but its update: from 0.1.0 a daily workflow rewrites its description from
  `dependencies.json` (CIN-3.3); before that, the specification author does it at each sweep.
- **DEP-3.2.** **The warning.** When a row turns yellow or red, the specification author comments
  once on the request issue of the needed module, in its own repository (FLU-8.1): which row,
  who waits, the date needed and the days of delay. A row that turns green again is said once
  too.
- **DEP-3.3.** **What each module does,** asked in its request issue: it reads the board at the
  start of each specification session, and it answers on its request issue when a promised
  version or date changes. It is the module's decision how it records this (PRI-1).
- **DEP-3.4.** **The daily round.** Every day, whichever session holds the role of
  specification author: reads every request issue of `ornis` in the modules and its new comments;
  changes `dependencies.json` by a specification pull request when an answer changes a row;
  rewrites the board; and gives the warnings of DEP-3.2. The round is written in
  `.claude/handoff.md` with its date, so a new session knows where the last one stopped.
- **DEP-3.5.** **A module that does not answer.** When a request or a warning has no answer from
  its module after 3 days, the specification author tells the maintainer once, with a
  recommendation (FLU-11.3): which module, which request, since when, and what waits on it. It
  tells him again every 7 days while there is still no answer.
