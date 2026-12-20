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
- **Issues, in order:** #81, the local authority and the names, done (PR #85, merged
  2026-12-20; its spec-defect #83 answered in #84; lifetimes of the authority in #87, from its
  review). #82, the program `ornis-practical-test`, its CI job and its release: its spec-defect
  #88 (ten points) was answered in #89; a session started on 2026-12-20 at 22:20 stopped on a
  second spec-defect, #92 (ports, the Linux files of the candidate, its commands, its
  administration calls, `--version`), answered in the pull request that closes #92. A third session
  stopped on #94 (the client on later runs, the Windows service and firewall, readiness,
  `groups`, the version, the stream), answered in the pull request that closes #94; a new
  session takes #82 once it merges. Review its pull request against PRT and the
  review note of #85 (Windows key permissions, now in #82's "Files").
- **Candidates**, pinned in `spec/platform/practical-test.json`: Pocket ID 3.3.0 (BSD-2-Clause,
  a program for each platform); Rauthy 0.38.4 publishes source archives only, so it is red for
  M7 and M18.
- **Devices** (PRT-1.1): the server is an Alienware Area-51m R2 with Windows; the office
  computer is a Surface Pro 8; the phone is a Galaxy S24 Ultra and the tablet a Galaxy Tab S8.
  No iPhone. The maintainer gets a guide in Spanish without commands, as a Claude doc, before
  the device tests (PRT-5.3); not written yet. Pocket ID's settings, commands and administration
  calls, taken from its source at `v3.3.0`, are in `spec/platform/practical-test.json`.
- **Then:** #97, the CI checks `version` and `turn` of decision 55 (after #82, same files).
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

- #82 and its session (above); its pull request when it opens.
- #28, the board, re-rendered at every daily round.
- Menura asked on menura#850 for the SHA-256 of `ornis-0.1.0-linux-x86-64.tar.gz` for its 1.6.0;
  answered on 2026-12-20 (`daf2f9c8…7e15`). Menura 1.6.0 is not released yet.

## Requests to modules

On the "ornis request" issues: mergus#783, menura#850, accipiter#348, ceyx#614, nucifraga#1.
Every active module adopted issues by area, dates and the hand-over. Accipiter has not answered
the request to regroup its open issues by area (sent 2026-12-20): tell the maintainer on
2026-12-23 if it still has not (DEP-3.5). Nucifraga starts in January 2027; its silence is not
reported before then.

## Decisions

Since the hand-over before: 53 the licence of `ornis` is Apache-2.0; 54 `ornis` 0.1.0 is tagged on
2026-12-20 without a freeze day, and 0.2.0 moves up to 2026-12-25. 55 CI enforces the hand-over: checks `version` and `turn` (FLU-14.11,
FLU-14.12), asked of every module.

## Decisions pending

None.

## To verify

wixl service installation; Rauthy as a candidate (no program published); passkeys over `.local`
names and trust installation per browser (PRT-4.3); the Windows DNS client registration versus
mdns-sd (P5); SignPath eligibility (decision 40); a proxy for `--release` if the pilot needs one
(DLV-14.15). See `spec/platform/open-requests.md`.
