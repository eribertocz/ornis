# Hand-over of the specification author

Rewritten whole when a version closes (FLU-14.3), kept current during it (FLU-14.5). Read
`AGENTS.md`, this file and `.claude/lessons.md`, then run `open-version` (FLU-14.4, FLU-14.9).

## Released

- `v0.2.2` on 2026-12-23: `ornis-delivery` knows C6 1.1 and refuses archives read in two ways (decision 68).
- `v0.2.1` on 2026-12-22, https://github.com/eribertocz/ornis/releases/tag/v0.2.1: on Windows the
  names of the practical test come from the own responder (#143, decision 56), and `start` states why
  it cannot go on (#147). 50 files.
- `v0.2.0` on 2026-12-22, the program `ornis-practical-test`. On the devices it stopped at P1: no
  computer found `prueba.local`.
- `v0.1.1` on 2026-12-21, Menura's release workflow in CMP-6 (decision 55).

## Next version

**0.2.x is closed.** The device test ended on 2026-12-22 and the maintainer removed the test roots. The
report is `spec/reports/practical-test.md`: no red.

**#154, #155 and #210 are merged; #156 is under way** since 2026-12-24 09:00 UTC. #157 to #161 use no neighbor and start each when
the one before is merged; only #162 waits for Mergus 0.9.0, Accipiter 0.7.0 and Ceyx 0.4.0 (RDM-2.7).

**0.3.0**, the office door on Windows and Linux. Specified, reviewed twice by a session without
context (#149; the changes of its second round were not reviewed again), with its architecture
(ARC) and its coverage (`spec/coverage/0.3.0.md`).

- **Issues, in order, one at a time:** #154 foundation; #155 services and privileges; #156 network
  and certificates; #157 own domain; #158 identity and people; #159 backups; #160 console; #161 first
  start and rescue; #162 installers and joint test.
- **An attack on the rules of #155 to #159** by a session without context found 25 gaps, closed in #181; drawing the
  screens found more, closed in #184. The rule IDs, "Read" and "Files" of #155 to #161 are up to date.
- **Sketches (EXP-7.3):** https://claude.ai/artifact/NQNCAJ588Pv8M5VoKkjv3r. The maintainer sees every sketch and every
  real screen at this one link (`#real`), never as loose images. The second version,
  with the tokens of Ceyx, waits for the approval of the maintainer. Once approved: its sentences go to `texts.md`, and the tokens it lacks are asked of Ceyx.
- **Before the release (#162):** prove on real devices the points "To verify" of INS-6.6, NET-2.4 and ACS-6.6, and read a printed
  sheet with real cameras (decision 63).
- **#158 starts with evidence** on ACS-6.4, M20 and M4 against Pocket ID; the specification author
  answers it there.
- **Facts on Pocket ID 3.3.0** proved or read on 2026-12-22: in the body of #158.
- **Results sheet of the devices:** https://claude.ai/artifact/CEEKt77DUBwGo4rvjUgxSw (Spanish). The
  devices of the maintainer: two Windows computers, an Android phone and an Android tablet; no
  device of Apple.
- **Dates.** None for 0.3.0 until #154 and #155 are merged; then propose one, with the pilot and the
  later versions (RDM-4.13).
- **From the report, to specify:** #161, a warning about a wrong clock and about the cost of changing the
  name; #155, a service says that it is stopping. M4 is settled: ACS-1.8 to ACS-1.10, proved.

## Neighbors

Read 2026-12-24 from the published releases. Dates and margins: the board #28.

| Neighbor | Last release | Needed by `ornis` |
|---|---|---|
| Mergus | v0.8.0 (2026-12-21, pre-release) | A C6 release for 0.3.0 (Mergus 0.9.0) |
| Menura | v1.7.0 (2026-12-24), passes `ornis-delivery` 0.2.2 | Its C6 release. Accipiter 0.7.0 accepts the compiled plan of 1.6.2 |
| Accipiter | v0.7.0 (2026-12-24) | 0.7.0 for 0.3.0; 0.12.0 for 0.5.0 |
| Ceyx | v0.3.0 (2026-12-23) | 0.4.0 C6 delivery for 0.3.0; 0.17.0 for 0.6.0 |
| Nucifraga | No release | 0.3.0, for the row "Not numbered" of the roadmap (RDM-1.3) |

## Open items

- #28, the board, re-rendered at every daily round.
- **Nucifraga (RDM-1.3).** Everything it asked (#232, #234 to #242, #258) is accepted, with its version in
  `spec/requests/nucifraga.md`. The version that installs it has no number: propose it when Nucifraga publishes 0.2.0.
- The "Delivery check" issues that passed can be closed once the maintainer agrees.
- C6 1.1 (#192): once merged, send `spec/requests/c6-1.1.md` and create the implementation issue of the check that knows it, before #158.
- **After the merges of 2026-12-23:** add PRC-2.6 to #155, `ORN_BKP_SEALS_UNREACHABLE` to #159 and NET-4.7 to #160; remove "Before it starts" from #158.
- **0.4.0** is written: upgrades (#196), server door (#198) and C2 (#200), after a review that found 25 gaps. Its issues, by area and in this order: finding a
  row; the upgrade in the office door; engine and images; the server door in use; C2 and the release. Then ask the neighbors: a
  shared example from Mergus to a dashboard with its figures; containers with a read-only root; an image for the tools.
- OPEN-16: Accipiter answered with the key `mergus.location`; check that the sheet of Mergus 0.9.0 lists the place `gold`, before #162.

## Requests to modules

On the "ornis request" issues: mergus#783, menura#850, accipiter#348, ceyx#614, nucifraga#1.
OPEN-15 (`http://localhost` for the trial door) is not sent: it enters C6 1.1 first (DLV-1.6). Ceyx
refuses that address outside its development mode today; Accipiter was not confirmed.

## Decisions

55 Menura's release workflow, `ornis` 0.1.1; 56 the fault of P1 is fixed and proved in CI before the
maintainer repeats the test, `ornis` 0.2.1; 57 the next version is specified and its issues prepared
ahead, medium or large and explicit; 58 the own domain is offered, never required; 59 no date for
0.3.0 yet, and #154 starts now; 60 `jiff`; 61 `rustix`; 62 `lettre` and `jsonwebtoken`; 63 `qr`.

## Decisions pending

- None now. Next: the sketches of EXP-7.3 and the date of 0.3.0.

## To verify

wixl service installation (#162); Rauthy (no program published); passkeys over `.local` and trust
per browser (PRT-4.3); a question for a name from another device through the firewall of Windows,
which CI could not prove; one passkey removed and administration apart in Pocket ID (#158).
See `spec/platform/open-requests.md`.
