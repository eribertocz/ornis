# Performance and measurement

## Purpose

How every number of this specification is measured, so that a target is a measurement and not an
opinion.

## Depends on

[`testing.md`](testing.md) (TST-5).

## PRF-1 Measurements

| Number | Metric | Conditions | Rule |
|---|---|---|---|
| First start in 15 minutes | Wall time from opening the downloaded installer to the first sign-in of the first administrator | Offline package already downloaded; reference machine; a person of TST-4 | EXP-2.1 |
| Screen answer in 1 second | Time from the action to the first visible change, in Playwright | Reference machine, Chromium | EXP-2.2 |
| `ornis` under 50 MB | Private memory (Linux PSS, Windows private working set, macOS physical footprint) after 1 hour idle | Office door | PRC-1.2 |
| 8 GB and 4 GB computers | The joint test passes with the memory limited to that size | Reference machine | INS-7.1 |

- **PRF-1.1.** Numbers measured by people are recorded in `spec/coverage/<version>.md` with the
  task, the time and the result.
