---
name: close-version
description: Close a released version and leave the hand-over so a new session can start without context. Use when the release tag of a version is pushed or asked to close a version.
---

# Close a version

Follow FLU-14.3 exactly:

1. Check that the tag and its release exist: `gh release view <tag>`. If not, stop.
2. Delete every scheduled task this session created, and confirm no implementation session is
   still working.
3. Rewrite `.claude/handoff.md` completely, with exactly the sections `## Released`,
   `## Neighbors` (read again that day), `## Next version`, `## Open items`,
   `## Requests to modules`, `## Decisions pending` and `## To verify`. No secret; no neighbor
   version from memory (FLU-14.6).
4. Write into `AGENTS.md` or the specification every rule the maintainer gave in conversation
   that the repository lacks, and every lesson into `.claude/lessons.md`.
5. Run `python3 scripts/build_index.py --check`.
6. Open one specification pull request on `spec/handoff-<version in words>` with all of it.
   Tell the maintainer, in one short line in Spanish, that he merges it before the next session.
