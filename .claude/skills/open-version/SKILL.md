---
name: open-version
description: Start a roadmap version from a clean session: read the hand-over, check the neighbors and present the plan to the maintainer. Use at the start of a version or of a new specification session.
---

# Open a version

1. Read, in this order: `AGENTS.md`, `.claude/handoff.md`, `.claude/lessons.md`,
   `spec/README.md`, `spec/roadmap.md`, the rule scope of the version and the files it names
   (FLU-14.4). The version is already specified and its issues exist (FLU-14.7): review them,
   fix the gaps you find, and never redo what is done (FLU-14.9).
2. Read the last release, its release notes and the roadmap of every neighbor with
   `gh release view` and `gh api`, and write them with the date in "Neighbors" of
   `.claude/handoff.md` (RDM-2.2). Never from memory (RDM-2.6).
3. If a release answers a request of `ornis` or changes the plan, tell the maintainer at once
   (RDM-2.5). Propose the number of the version that installs Nucifraga when RDM-1.3 asks for it.
4. Open the requests to the modules that the version lists, as issues titled
   `ornis request: …` in their repositories, from `spec/requests/`; there only issues and
   comments (FLU-8.1).
5. Present the plan to the maintainer, short and in plain Spanish. Its first line names each
   neighbor version needed and whether it is released today (RDM-2.4). Ask him for the target
   date (RDM-4.11).
6. When he approves, run `create-issues`.
7. From then on, do the daily round of DEP-3.4 every day, and tell the maintainer of a
   module that does not answer (DEP-3.5).
