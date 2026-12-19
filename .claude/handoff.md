# Hand-off of the specification author

## How a session starts

1. Read `AGENTS.md`.
2. Before any other work, read the last release, its release notes and the roadmap of every
   neighbor (RDM-2.2), and update "Neighbors" below with the date. Write each version from its
   published release, never from memory (RDM-2.6).
3. If a release answers a request of `ornis` or changes what a planned version needs, tell the
   maintainer at once, with the effect on the plan and a recommendation (RDM-2.5).
4. Then read `.claude/lessons.md` and the sections below, and continue (FLU-14.4).

## Neighbors (read 2026-12-19)

| Neighbor | Last release | What the next version of `ornis` (0.1.0) needs | Later versions need |
|---|---|---|---|
| Mergus | v0.7.0 (2026-12-14, pre-release) | Nothing | A C6 release (0.3.0) |
| Menura | v1.5.0 (2026-12-17) | Nothing | A C6 release of its program (0.3.0) |
| Accipiter | v0.4.0 (2026-12-18, pre-release) | 0.4.0: released | 0.5.0 local directory storage (roadmap row 0.5.0, decision 0111 merged 2026-12-19), not released; 0.12.0, not released |
| Ceyx | v0.2.0 (2026-12-19, pre-release) | Nothing | A C6 release (0.3.0); 0.16.0 host (roadmap), not released |
| Nucifraga | No release | Nothing | Not before its first release |

## Where the last session stopped

The specification was drafted outside the repository, with the maintainer's agreement, until it
was complete. Maintainer decisions 1 to 41 are in `spec/decisions/0003-platform-duties.md`.

## Daily round (DEP-3.4)

Last round: 2026-12-19. Board #28 rewritten; answers of Mergus, Ceyx, Accipiter and Menura
taken in by #31. No answer yet: Nucifraga (not started). Next round: 2026-12-20.

## Requests to modules

Opened 2026-12-19 [Maintainer, decision 41]:

| Module | Issue | Answer |
|---|---|---|
| Mergus | eribertocz/mergus#783 | C6 in steps: 0.8.0 names and signatures (target 2027-01-06), 0.9.0 sheet, image and check, 0.10.0 language key. Its asks answered by #21: the project directory is a place of `state[]` (DLV-6.1); its JSON Lines events count as logs when they meet DLV-7.4 |
| Menura | eribertocz/menura#850 | A program of kind `tool` in 1.6.0 (target 2027-01-31); item-by-item answer to come |
| Accipiter | eribertocz/accipiter#348 | Delivery in 0.5.0 (target 2027-02-12) if `ornis` 0.1.0 publishes C6 and the check in time, else 0.6.0; aliases in 0.12.0; OPEN-9 does not apply |
| Ceyx | eribertocz/ceyx#614 | C6 in 0.4.0 (no date). Its asks answered by #21: new bindings (DLV-6.7), `stop_seconds` up to 300, a backup file inside `{destination}`. Proposes back-channel logout for OPEN-2: to decide with ACS-4.4 |
| Nucifraga | eribertocz/nucifraga#1 | Not started yet |

## First steps of 0.1.0

1. Run `open-version` (neighbors read again, requests opened, plan presented).
2. Prepare for the maintainer the text of the application for the free SignPath signature
   [Maintainer, decision 40].
3. Create the issues of 0.1.0 with `create-issues`.

## To verify

wixl service installation; Windows programs of Pocket ID and Rauthy; Rauthy licence; passkeys
over `.local` names; trust installation in each browser; sigstore-rs conformance (TEC);
SignPath eligibility; growth topology with Accipiter 0.5.0. See `spec/platform/open-requests.md`.
