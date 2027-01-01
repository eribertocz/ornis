# 0006 — The library that draws and reads the code of the recovery sheet

**Date:** 2026-12-23 · **Proposed by:** specification author (ARC-4.5) · **Approved by:** the
maintainer, by merging its pull request (decision 63)

## Context

The recovery sheet has a QR code that the page draws (BKP-2.3) and that the first start and the console read with the camera, without the
image leaving the page (BKP-5.1). Read on 2026-12-23 in the npm registry, OSV and the repositories of each library.

## Comparison

| | `qr` 0.7.2 | `zxing-wasm` 3.1.9 | `jsqr` 1.4.0 | `@zxing/library` 0.23.0 |
|---|---|---|---|---|
| Standard | QR Code, ISO/IEC 18004; draws and reads | The same | Reads only | Draws and reads |
| Released; last commit | 2026-09-28; 2026-12-08 | 2026-12-11; 2026-12-20 | 2021-04-24; 2021-08-24 | 2026-04-29; 2026-04-29, in maintenance mode |
| Licence | MIT or Apache-2.0 | MIT | Apache-2.0 | Apache-2.0 |
| Security history | No advisory; signed provenance in npm | The same | No advisory; no provenance | No advisory; signed provenance |
| Dependencies | None | 1, only types | None | 1 |
| Size of the reader, compressed | 16.8 kB | 428 kB | 46 kB | 119 kB |
| Needs from the content policy | Nothing | `'wasm-unsafe-eval'` | Nothing | Nothing |
| Images read, of 112 | 96 | 103 | 88 | 75 |
| Time of a reading, median | 4.2 ms | 4.4 ms | 27.7 ms | 7.8 ms |
| Exit cost | One interface names it (ARC-2.2) | The same | The same | The same |

The images were synthetic, of 1280 by 720, in Chromium, in 14 conditions of turn, blur, light and tilt. No library gave a wrong text.
The programming interface of the browser, `BarcodeDetector`, is missing on Windows and Linux. `qr-scanner` has had no commit since 2022.

## Decision

`qr`. It needs no exception in the content policy, has no dependency and one library both draws and reads. `zxing-wasm` reads
a little better, but it asks for a weaker policy on the page that receives the recovery key, and by default it fetches its program from another
host. It is the replacement if `qr` is abandoned.

Risks accepted: one person maintains it, its reader is new (2026-08) and it read 4 of 8 images turned 45 degrees. So its version is exact, the
images of the comparison are tests, the page asks to hold the sheet straight and keeps trying, and typing is always beside it.

## Not verified

A real camera, printed paper, Firefox, Safari and a phone: they are tried with a real sheet before the release of 0.3.0 (#162). [To verify]
