# Hand-over of the specification author

Rewritten whole when a version closes (FLU-14.3), kept current during it (FLU-14.5). Read
`AGENTS.md`, this file and `.claude/lessons.md`, then run `open-version` (FLU-14.4, FLU-14.9).

## Released

`v0.1.0` on 2026-12-20, https://github.com/eribertocz/ornis/releases/tag/v0.1.0: C6 1.0, the
program `ornis-delivery` with `ornis-sigstore`, the compatibility table, CI, the release workflow
and the daily watch. 50 files for five platforms, signed with Sigstore. Tagged the day #76
merged, without a freeze day (decision 54). The first release run stopped at its `tag` job
because CI on `main` was still running; a re-run of the failed jobs passed.

## Next version

0.2.0, the practical test of RDM-3.3 (`spec/behavior/practical-test.md`, PRT).

- **Dates.** Implementation from 2026-12-21 to 2026-12-24, freeze and tag on 2026-12-25
  (decisions 48, 54; RDM-4.12 if it ends early).
- **Issues, in order** (created once the PRT pull request merges, FLU-4.2): first the local
  authority and the names (NET-2.1 to NET-2.4, NET-2.7, PRT-4); then the program
  `ornis-practical-test`, its CI job and its release (PRT-2, PRT-3, PRT-5, PRT-6, DLV-14.16).
- **Candidates**, pinned in `spec/platform/practical-test.json`: Pocket ID 3.3.0 (BSD-2-Clause,
  a program for each platform); Rauthy 0.38.4 publishes source archives only, so it is red for
  M7 and M18.
- **Devices** (PRT-1.1): the server is an Alienware Area-51m R2 with Windows; the office
  computer is a Surface Pro 8; the phone is a Galaxy S24 Ultra and the tablet a Galaxy Tab S8.
  No iPhone. The maintainer gets a guide in Spanish without commands, as a Claude doc, before
  the device tests.
- **Then:** the report of RDM-3.4. No issue of 0.3.0 is created before it.

## Neighbors

Read 2026-12-20 from the published releases. Dates and margins: the board #28,
https://github.com/eribertocz/ornis/issues/28. 0.2.0 needs no neighbor.

| Neighbor | Last release | Needed by `ornis` |
|---|---|---|
| Mergus | v0.7.0 (2026-12-14, pre-release) | A C6 release for 0.3.0 (Mergus 0.9.0) |
| Menura | v1.5.0 (2026-12-17) | 1.6.0, its C6 release, for 0.3.0; it waited for `ornis` 0.1.0, now out |
| Accipiter | v0.4.0 (2026-12-18, pre-release) | 0.5.0 local directory storage for 0.3.0; 0.12.0 for 0.5.0 |
| Ceyx | v0.2.0 (2026-12-19, pre-release) | 0.4.0 C6 delivery for 0.3.0; 0.17.0 for 0.6.0 |
| Nucifraga | No release | Not before its first release |

## Open items

- #77, the real dates of 0.1.0 and 0.2.0 (closes #78), until the maintainer merges it.
- #28, the board, re-rendered at every daily round.
- The session of #19 is archived; no implementation session runs.

## Requests to modules

On the "ornis request" issues: mergus#783, menura#850, accipiter#348, ceyx#614, nucifraga#1.
Every active module adopted issues by area, dates and the hand-over. Accipiter has not answered
the request to regroup its open issues by area (sent 2026-12-20): tell the maintainer on
2026-12-23 if it still has not (DEP-3.5). Nucifraga starts in January 2027; its silence is not
reported before then.

## Decisions

Since the last hand-over: 53 the licence of `ornis` is Apache-2.0; 54 `ornis` 0.1.0 is tagged on
2026-12-20 without a freeze day, and 0.2.0 moves up to 2026-12-25.

## Decisions pending

None.

## To verify

wixl service installation; Rauthy as a candidate (no program published); passkeys over `.local`
names and trust installation per browser (PRT-4.3); the Windows DNS client registration versus
mdns-sd (P5); SignPath eligibility (decision 40); a proxy for `--release` if the pilot needs one
(DLV-14.15). See `spec/platform/open-requests.md`.
