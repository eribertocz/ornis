---
name: close-version
description: Close a released version and leave the hand-over so a new session can start without context. Use when the release tag of a version is pushed or asked to close a version.
---

# Close a version

Follow FLU-14.3 exactly:

1. Check that the tag and its release exist: `gh release view <tag>`. If not, stop.
2. Specify the next version and create its issues by area, medium or large, every file checked
   (FLU-14.7, FLU-4.3, FLU-4.4): run `create-issues`.
3. Close everything: no implementation session working, no pull request open without a reason
   written in the hand-over, every scheduled task this session created deleted.
4. Rewrite `.claude/handoff.md` completely, in at most one page, with exactly the sections
   `## Released`, `## Next version` (dates of implementation, freeze and tag; issues in order),
   `## Neighbors` (read again that day, with the link of the board #28), `## Open items`,
   `## Requests to modules`, `## Decisions` (since the last hand-over), `## Decisions pending`
   and `## To verify`. "Open items" says where the installation of Nucifraga stands (RDM-1.3). No secret; no neighbor version from memory (FLU-14.6).
5. Add to `.claude/lessons.md` what the version taught, never rewriting it whole (FLU-14.8).
6. Write into `AGENTS.md` or the specification every rule the maintainer gave in conversation
   that the repository lacks.
7. Run `python3 scripts/build_index.py --check`.
8. Open one specification pull request on `spec/handoff-<version in words>` with all of it.
   Tell the maintainer, in one short line in Spanish, that he merges it before the next session.
