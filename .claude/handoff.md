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

## Requests to modules

None sent yet. At the start of 0.1.0 the specification author opens the five issues of
`spec/requests/c6-1.0.md`, titled `ornis request: …`, one in each module repository, and only
issues and comments there [Maintainer, decision 41].

## First steps of 0.1.0

1. Run `open-version` (neighbors read again, requests opened, plan presented).
2. Prepare for the maintainer the text of the application for the free SignPath signature
   [Maintainer, decision 40].
3. Create the issues of 0.1.0 with `create-issues`.

## To verify

wixl service installation; Windows programs of Pocket ID and Rauthy; Rauthy licence; passkeys
over `.local` names; trust installation in each browser; sigstore-rs conformance (TEC);
SignPath eligibility; growth topology with Accipiter 0.5.0. See `spec/platform/open-requests.md`.
