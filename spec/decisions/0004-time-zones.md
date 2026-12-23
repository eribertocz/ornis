# 0004 — The library of time zones

**Date:** 2026-12-23 · **Proposed by:** specification author (ARC-4.5) · **Approved by:** the
maintainer, by merging its pull request (decision 60)

## Context

PRC-4.1 runs work at a local hour and covers both days of the clock change; PRC-4.3 names the time
zone of every time shown. The standard library of Rust knows no time zone.

## Comparison

Measured on 2026-12-23 with `cargo tree` for Linux, Windows and macOS, crates.io and OSV.

| | `jiff` 1.1.1 | `chrono` 0.4.46 with `chrono-tz` and `iana-time-zone` |
|---|---|---|
| Standard | IANA zones, RFC 9557 | IANA zones |
| Hour skipped or repeated | Its own case, with both offsets | Its own case, without the instant of the change |
| Maintenance | Released 2026-12-09 | RUSTSEC-2026-0543: unmaintained; `advisories` of CIN-1 refuses it |
| Licence | MIT or Unlicense; taken as MIT (TEC-4.1) | MIT or Apache-2.0 |
| Crates on Linux, Windows, macOS | 2, 5, 2 | 9, 18, 10 |
| Zones | The system's; its own copy only on Windows | A copy in the program, old until the next release |
| Exit cost | One crate names it (ARC-2.2) | The same |

## Decision

`jiff`, named only by the crate that is the door of the clock.
