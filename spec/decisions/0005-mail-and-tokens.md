# 0005 — The libraries for mail and for tokens

**Date:** 2026-12-23 · **Proposed by:** specification author (ARC-4.5) · **Approved by:** the
maintainer, by merging its pull request (decision 62)

## Context

`ornis` sends invitations and notices through the mail server of the customer (ACS-6.2, NTC-1.2),
and validates the ID tokens of the person who signs in to the console (ADM-1). Measured on 2026-12-23 with
`cargo tree` for Linux, Windows and macOS, crates.io and OSV; the crates counted include those that `ornis`
already has.

## Mail

| | `lettre` 0.11.26 | `mail-send` 0.7.0 |
|---|---|---|
| Standard | SMTP, RFC 5321; TLS from the start or by STARTTLS | The same |
| Security history | 14 advisories, all fixed; 11 of them published in 2026 and fixed between November and December | None published |
| Use | 11.9 million recent downloads | 0.24 million |
| Licence | MIT | MIT or Apache-2.0 |
| Crates | 68, 68, 71 | 30, 27, 32 |
| TLS | `rustls` with `aws-lc-rs`, without its default features | The same |
| Exit cost | One crate names it (ARC-2.2) | The same |

`lettre`. Its advisories come from being examined in depth, and each was fixed; no advisory in a library with
fifty times less use says little. In exchange: 0.11.26 is the oldest version allowed, `native-tls` and its
transports to files and to `sendmail` stay out, and `ornis` itself refuses a line break or a control character in
every address, name and subject before the library sees it.

## Tokens

| | `jsonwebtoken` 12.0.0 | `openidconnect` 4.1.0 |
|---|---|---|
| Standard | JWS, JWT, JWK; the flow is written by `ornis` | The whole flow of OpenID Connect |
| Security history | 1 advisory, fixed in 10.3.0 | None of its own, but it brings `rsa`, with RUSTSEC-2023-0071 without a fix, and `chrono`, unmaintained: `advisories` of CIN-1 refuses both |
| Use | 93 million recent downloads | 7.3 million |
| Licence | MIT | MIT |
| Crates | 21 on each system | 134, 133, 134 |
| Cryptography | `aws-lc-rs`, already in the program | Its own set of crates |
| Exit cost | One crate names it (ARC-2.2) | The same |

`jsonwebtoken`, with only the feature `aws_lc_rs`. The algorithms accepted are a fixed list of `ornis`, never
the one that the token names, and a key is used only with the algorithm of its type.
