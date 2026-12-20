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
- **DEP-1.6.** **The versions of each module.** The table also lists, for each module, every
  version of its roadmap with its target date, or none yet, and its theme, from the same sources
  as DEP-1.4. The board shows them first as a timeline, each version as its five days
  (RDM-4.5) ending on its date, then as a list with the days left to each date.
- **DEP-1.5.** The table is read again, and corrected, at every sweep of the specification author
  (FLU-12.2) and at the start of every version (RDM-2.2).

## DEP-2 The light of a row

- **DEP-2.1.** Each row has one light, computed from the table and the date of the day:

| Light | When |
|---|---|
| Green | The needed version is released; or it is promised for a date at least 2 days before `needed_by`; or it has no promised date while `needed_by` is 10 days away or more [Default] |
| Yellow | Not released, and promised for a date less than 2 days before `needed_by`, or on it |
| Red | Promised for a date after `needed_by`; or no promised date while `needed_by` is less than 10 days away [Default] |
| White | `needed_by` is not known yet |

- **DEP-2.2.** A row whose light would be both yellow and red is red. "Days away" is `needed_by`
  minus the date of the day, in whole days: a `needed_by` already past is less than 10 days away.
- **DEP-2.3.** The margins follow the length of a version: at most five days (RDM-4.5). Two days
  of margin let a promise slip by the freeze day and one day more; ten days are two versions.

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

## DEP-4 The shared runners

- **DEP-4.1.** **One pool.** Every repository of the platform belongs to one GitHub account, so all
  of them share one pool of free hosted runners. A queue in one module delays every module.
  The pool is a dependency of the whole platform, and the board shows it (DEP-4.4).
- **DEP-4.2.** **The rules of the platform for the pool,** asked of every module on its request
  issue. Each module writes them in its own way (PRI-1), and `ornis` follows them too:
  1. **Cancel superseded runs.** A new push to a branch cancels the runs of its earlier commits,
     with `concurrency` and `cancel-in-progress`, keyed by workflow and branch.
  2. **Skip what did not change.** A change of text only, the specification included, does not
     build or test the code.
  3. **The full matrix after the quick checks.** macOS, Windows and every browser start only after
     the checks on Linux pass on the same commit. On a pull request, they run only where they
     prove something.
  4. **Caches and time limits.** Build caches are keyed by the lock files. Every job has a time
     limit, so that a job that hangs frees its runner.
  5. **One push per round.** An implementation session pushes once per round of work or review,
     never once per commit, and never only to see what CI says.
  6. **Staggered nightly runs** (DEP-4.3).
  7. **Clean the queue.** A module cancels every run that can no longer be merged: a superseded
     commit, a pull request carried by another, a closed pull request.
- **DEP-4.3.** **Nightly hours.** Each module gives, on its request issue, the UTC start times of
  its scheduled workflows. No two modules start their heaviest runs in the same hour. When two
  collide, the specification author asks the module that wrote its times later to move. The
  times known are:

| Module | Workflow | Start (UTC) | Source |
|---|---|---|---|
| `ceyx` | `garbage` | 01:23 | [ceyx#614](https://github.com/eribertocz/ceyx/issues/614#issuecomment-7875779605) |
| `ceyx` | `full-matrix`, `ci-time` | 02:41 | same |
| `ceyx` | `storage-load` | 03:17 | same |
| `ceyx` | `advisories` | 04:23 | same |
| `accipiter` | `fuzz` (heaviest) | 05:13 | [accipiter#348](https://github.com/eribertocz/accipiter/issues/348) |
| `accipiter` | `chaos` (from 0.9.0) | 06:07 | same |
| `accipiter` | `advisories` | 07:29 | same |
| `accipiter` | `upstream-watch` | 07:47 | same |
| `menura` | `ossie-watch` (light) | 05:23 | [menura#850](https://github.com/eribertocz/menura/issues/850) |
| `menura` | `dependency-watch` (light) | 06:47 | same |
| `mergus` | None | — | [mergus#783](https://github.com/eribertocz/mergus/issues/783) |

- **DEP-4.4.** **The pool on the board.** At each update, the board shows the runs that are
  running and the runs that are waiting in each repository, read from the public Actions
  interface of each repository, read only: its last section, `## Runs of the shared runners
  (DEP-4.4)`, is a table `| Repository | Running | Waiting |` with one row per repository of
  CMP-6, in the order of CMP-6, counting the runs whose status is `in_progress` and `queued`. When a module has more than 20 runs waiting at an
  update, the specification author asks it once that day, on its request issue, to clean its
  queue (DEP-4.2, item 7).
