# Technology

## Purpose

The approved languages, libraries, tools and standards of `ornis` [Maintainer, decision 28].
Anything else needs ENG-1.5. Versions are pinned in `Cargo.lock`, `package-lock.json` and the
workflows; this file names what is approved and for what.

## Depends on

[`standards.md`](standards.md) (ENG-1.2, ENG-1.5).

## TEC-1 Approved

| Area | Choice | Licence |
|---|---|---|
| Language | Rust, stable | MIT/Apache-2.0 |
| Console | TypeScript (strict), Svelte 5, Vite; Ark UI, Lucide, Inter and ICU MessageFormat as in Ceyx | MIT; Inter OFL-1.1 |
| Asynchronous runtime, HTTP | tokio, hyper, hyper-util, axum, hyper-rustls | MIT |
| TLS | rustls with aws-lc-rs; rustls-platform-verifier for public roots | Apache-2.0/MIT/ISC; aws-lc also OpenSSL |
| Formats | serde, serde_json, toml, toml_edit (to change keys of a file and keep the rest, DLV-6.11), semver, plist | MIT/Apache-2.0 |
| Logs | tracing | MIT |
| System calls on Linux and macOS | rustix, named only by `ornis-durable`, by `ornis-clock` (only the clock that counts the sleep of the computer) by `ornis-local-call` (only the account of the other end, ARC-1.3 and ARC-1.4) and, from #155, by the programs that touch files with more rights than `ornis` [Maintainer, decision 61] | Apache-2.0/MIT |
| Time zones | jiff, named only by the crate of the clock [Maintainer, decision 60] | MIT |
| Mail | lettre, from 0.11.26, without its default features, named only by the crate that sends mail [Maintainer, decision 62] | MIT |
| Tokens | jsonwebtoken with `aws_lc_rs`, named only by the crate that validates tokens [Maintainer, decision 62] | MIT |
| Code of the recovery sheet | `qr`, exact version from 0.7.2, in the browser, named only by the interface that draws and reads it [Maintainer, decision 63] | MIT or Apache-2.0 |
| Local authority | rcgen, x509-cert | MIT/Apache-2.0 |
| ACME | instant-acme (with ACME Renewal Information) | Apache-2.0 |
| DNS updates | hickory-proto (RFC 2136 with TSIG) | MIT/Apache-2.0 |
| Time stamps | cms and x509-cert of RustCrypto, for RFC 3161 | MIT/Apache-2.0 |
| QR code | qrcode | MIT/Apache-2.0 |
| Archives | flate2, zip, tar | MIT/Apache-2.0 |
| Programs | object, to read the symbol versions of Linux programs (DLV-2.3) [Maintainer, decision 43] | MIT/Apache-2.0 |
| Images | oci-spec | Apache-2.0 |
| Bills of materials | cyclonedx-bom, spdx; cargo-cyclonedx to produce them | Apache-2.0/MIT |
| Backups | age (the library), with its post-quantum keys only (BKP-2.2) [Maintainer, decision 73] | MIT/Apache-2.0 |
| Windows | windows-service, windows-sys (behind TEC-3) | MIT/Apache-2.0 |
| Linux | zbus, for Avahi over D-Bus and for the icon of the desktop (StatusNotifierItem) | MIT |
| Tray | tray-icon, on Windows and macOS | MIT/Apache-2.0 |
| Console tests | Playwright (official container for image tests), axe-core, Vitest | Apache-2.0; axe-core MPL-2.0 (test only) |
| Fuzzing | cargo-fuzz with libfuzzer-sys | MIT/Apache-2.0 |
| Tests of the certificates | Pebble, an ACME authority for tests, and BIND 9, a DNS server: only in tests, never shipped, each with its exact version, address and SHA-256 in `tests/acme/` [Maintainer, decision 77] | MPL-2.0 (test only) |
| Packages | MSI: msitools `wixl` (build tool, LGPL-2.1, not shipped) [To verify: service install support]; PKG: `pkgbuild` and `productbuild`; DEB: cargo-deb; RPM: cargo-generate-rpm | — |
| Release | GitHub Actions, `actions/attest-build-provenance`, Sigstore | — |
| Sigstore verifier | Go, stable, for the one program `ornis-sigstore` (TEC-5); sigstore-go and its module graph, pinned in `go.sum`; govulncheck; go-licenses to check TEC-4.1 | BSD-3-Clause (Go); Apache-2.0 (sigstore-go) |
| Advisories | OSV data with osv-scanner | Apache-2.0 |
| Standards | OpenID Connect, OAuth 2.0 introspection, ACME and ARI, RFC 2136, RFC 3161, Sigstore and TUF, SLSA, CycloneDX, JSON Schema, WCAG 2.2, OCI, Compose, mDNS | — |

- **TEC-1.1.** No tool with a fee or a paid licence is used, for any use [Maintainer, decision 30].

## TEC-2 Approved on condition

| Choice | Condition | Alternative |
|---|---|---|
| mdns-sd | Where no system responder runs, and on Windows (NET-2.1); coexistence tested in 0.2.0 | The router assistant (NET-2.6) |
| jsonschema | Limited to the delivery check | Hand-written checks of the schema |
| Pocket ID | Passes IDP-5, with a Windows program [To verify] | Rauthy, its licence and Windows program confirmed first |

## TEC-3 Crates allowed to use `unsafe`

| Crate | Door |
|---|---|
| `ornis-windows` | Service host, job objects, file permissions, certificate store, HTTP.sys reservations, the user interface language of the system |
| `ornis-macos` | Trust settings, mDNSResponder registration |

## TEC-4 Licences

- **TEC-4.1.** Linked into a shipped program: MIT, MIT-0, Apache-2.0, BSD-2-Clause, BSD-3-Clause,
  ISC, Unicode-3.0, Zlib [Maintainer, decision 50, for MIT-0 and Zlib]; and OpenSSL for aws-lc
  only, as in Ceyx. Typefaces: OFL-1.1. Build and test tools,
  not shipped: also MPL-2.0 and LGPL-2.1. Checked in CI.
- **TEC-4.2.** The bundled provider is a packaged program, not linked; its licence is stated in the
  notices of `ornis`.

## TEC-5 The Sigstore verifier

- **TEC-5.1.** **Why a second language.** The condition TEC-2 set on sigstore-rs failed in 0.1.0:
  version 0.16.0 failed 52 of 160 cases of the sigstore-conformance suite, and accepted bundles
  that must be rejected because it does not verify the proof of inclusion, the checkpoint or the
  signed entry timestamp (#9). The alternative of TEC-2 is taken: a verifier built on
  sigstore-go, the library of the Sigstore project [Default].
- **TEC-5.2.** **One program, one task.** `ornis-sigstore` is a Go program of this repository,
  under `tools/ornis-sigstore/`. It verifies one bundle against one file or digest, the trust
  material of DLV-14.10 and the expected issuer and subject of DLV-14.12, offline. It holds no
  other logic of C6: the other conditions of DLV-14.12 and every finding are decided by
  `ornis-delivery` from what it returns. The rules of `standards.md` apply to it as to the Rust code
  (sizes, documentation, typed errors, no global mutable state), checked with `gofmt`, `go vet`
  and the size check.
- **TEC-5.3.** **Its interface.** It reads its arguments from the command line, writes one JSON
  object on standard output and nothing else, and exits with `0` when the bundle is verified,
  `1` when it is not, and `2` when it could not run. The object holds `result`, one of
  `verified`, `signature_invalid` and `signer_unexpected`, and, when verified, the certificate
  extensions of the signer that DLV-14.12 names and, from 0.4.0, `trust`, `{"root":<n>,"timestamp":<n>}`, the versions of the metadata that it used (UPG-2.5). `ornis-delivery` maps `signature_invalid` to
  `ORN_DLV_SIGNATURE_INVALID`, `signer_unexpected` to `ORN_DLV_SIGNER_UNEXPECTED`, and exit `2`
  to `ORN_DLV_CHECK_INCOMPLETE`.
- **TEC-5.4.** **Shipped together, checked before use.** `ornis-sigstore` is built for every
  platform of DLV-2.2, reproducibly (`-trimpath`, no build identifier), and shipped in the same
  archive as `ornis-delivery` and `ornis`. Each of these programs holds the SHA-256 of the
  `ornis-sigstore` built with it, and refuses to run one whose hash differs, with exit 2. The
  program `ornis-sigstore` (`ornis-sigstore.exe` on Windows) and the directory `trust/` of
  DLV-14.10 are in the directory of the program that runs it. The SHA-256 is given at build time
  as 64 lower-case hexadecimal digits in the build variable `ORNIS_SIGSTORE_SHA256`; a program
  built without it verifies nothing and exits 2 with `ORN_DLV_CHECK_INCOMPLETE`.
- **TEC-5.5.** **Proved in CI.** The sigstore-conformance suite, verification cases, offline, runs
  on every platform of DLV-2.2, on every change of `tools/ornis-sigstore/` and before every
  release, against the verification core of `ornis-sigstore` in its test build (Go build tag
  `testroot`, never shipped). That build calls the same sigstore-go verifier with the same options
  as production: the transparency log entry with its proof of inclusion and checkpoint; the
  integrated time when the entry has a signed entry timestamp; every RFC 3161 time stamp of the
  bundle; and the signed certificate timestamp when the bundle is signed with a certificate. It also takes the case's `trusted_root.json` directly and accepts a
  managed key. The production policy (the statement of DLV-4.2, the TUF verification of DLV-14.10
  and the signer of DLV-14.12) is proved by tests named after those rules. Every case must pass, and
  a case is never skipped to pass.
