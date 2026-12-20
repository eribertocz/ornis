# Hand-over of the specification author

Kept current during the version (FLU-14.5); rewritten whole when it closes (FLU-14.3). Read
`AGENTS.md`, this file and `.claude/lessons.md`, then run `open-version` (FLU-14.4, FLU-14.9).

## Released

Nothing yet. The first release is 0.1.0.

## Next version

0.1.0, C6 1.0 and the program `ornis-delivery` (RDM-1).

- **Dates.** Implementation until 2026-12-22, freeze on 2026-12-23, tag `v0.1.0` on 2026-12-23
  (RDM-4.5, RDM-4.11). If the work ends early, the freeze is the next day and every later date
  moves up (RDM-4.12).
- **Done:** #7 CI without code, #8 workspace and findings, #9 Sigstore verifier, #10 release files
  and sheet, #13 release contents, #59 the fuzz check in `just check`.
- **Running:** #15, the program `ornis-delivery` (compatibility table, signatures, the check, the
  command), on `issue-15-delivery-program`; its answers are #63 (PR #64, merged) and #65
  (PR #68).
- **Last:** #19, the release workflow of `ornis` and the daily watch.
- **Then:** 0.2.0, the practical test of RDM-3.3 with the maintainer's devices: an Alienware
  Area-51m R2 with Windows as the server, a Surface Pro 8 with Windows as the office computer,
  a Galaxy S24 Ultra phone and a Galaxy Tab S8, both Android. No iPhone: the iOS points stay
  yellow until the pilot. The maintainer gets a guide in Spanish without commands.

## Neighbors

Read 2026-12-20 from the published releases. Dates and margins: the board #28,
https://github.com/eribertocz/ornis/issues/28, from `spec/platform/dependencies.json`.

| Neighbor | Last release | Needed by `ornis` |
|---|---|---|
| Mergus | v0.7.0 (2026-12-14, pre-release) | A C6 release for 0.3.0 (Mergus 0.9.0, 2026-12-27) |
| Menura | v1.5.0 (2026-12-17) | A C6 release of its program for 0.3.0 (Menura 1.6.0, 2026-12-25) |
| Accipiter | v0.4.0 (2026-12-18, pre-release) | 0.5.0 local directory storage for 0.3.0 (2026-12-23); 0.12.0 for 0.5.0 |
| Ceyx | v0.2.0 (2026-12-19, pre-release) | 0.4.0 C6 delivery for 0.3.0 (2026-12-29); 0.17.0 for 0.6.0 |
| Nucifraga | No release | Not before its first release |

## Open items

- #15 and its pull request when it opens; #68 (answers of #65) waits for the maintainer.
- #19, after #15.
- #28, the dependency board, re-rendered at every daily round.

## Requests to modules

All on the "ornis request" issues: mergus#783, menura#850, accipiter#348, ceyx#614, nucifraga#1.
Sent on 2026-12-20, each to every module:

| Request | Answered by |
|---|---|
| Issues by area (decision 46), and the rule in `AGENTS.md` | Mergus (MG-REQ-1705), Ceyx (ceyx#648) |
| Five-day versions and dates (decisions 48, 49) | Mergus, Menura, Accipiter, Ceyx; not Nucifraga |
| Days move up (decision 51) | Mergus (mergus#813) |
| `LICENSE` and `NOTICES` in archives (DLV-3.5, ornis#60) | Mergus (MG-REQ-1631, mergus#814) |
| Version hand-over (decision 52, ornis#67) | Menura (#874), Accipiter (#405), Mergus (#820, #821), Ceyx (#688) |
| Accipiter and Ceyx: regroup their open issues by area | Ceyx (ceyx#648); Accipiter no answer yet |

Nucifraga has not started: the maintainer expects it to start in January 2027. Its requests
wait on nucifraga#1 until then, and its silence is not reported under DEP-3.5 before it starts.

## Decisions

Since the specification was drafted (1 to 41 in `spec/decisions/0003-platform-duties.md`):
46 issues by area; 48 five-day versions (four of implementation, one of freeze); 49 a date for
every version of every module; 50 MIT-0 and Zlib licences; 51 days move up; 52 the version
hand-over.

## Decisions pending

None.

## To verify

wixl service installation; Windows programs of Pocket ID and Rauthy; Rauthy licence; passkeys
over `.local` names; trust installation in each browser; SignPath eligibility (decision 40);
growth topology with Accipiter 0.5.0; a proxy for `--release` if the pilot needs one
(DLV-14.15). See `spec/platform/open-requests.md`.
