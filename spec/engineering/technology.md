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
| Formats | serde, serde_json, toml, semver, plist | MIT/Apache-2.0 |
| Logs | tracing | MIT |
| Local authority | rcgen, x509-cert | MIT/Apache-2.0 |
| ACME | instant-acme (with ACME Renewal Information) | Apache-2.0 |
| DNS updates | hickory-proto (RFC 2136 with TSIG) | MIT/Apache-2.0 |
| Time stamps | cms and x509-cert of RustCrypto, for RFC 3161 | MIT/Apache-2.0 |
| QR code | qrcode | MIT/Apache-2.0 |
| Archives | flate2, zip, tar | MIT/Apache-2.0 |
| Programs | object, to read the symbol versions of Linux programs (DLV-2.3) [Maintainer, decision 43] | MIT/Apache-2.0 |
| Images | oci-spec | Apache-2.0 |
| Bills of materials | cyclonedx-bom, spdx; cargo-cyclonedx to produce them | Apache-2.0/MIT |
| Backups | age (the library) | MIT/Apache-2.0 |
| Windows | windows-service, windows-sys (behind TEC-3) | MIT/Apache-2.0 |
| Linux | zbus (Avahi and polkit over D-Bus) | MIT |
| Tray | tray-icon | MIT/Apache-2.0 |
| Console tests | Playwright (official container for image tests), axe-core, Vitest | Apache-2.0; axe-core MPL-2.0 (test only) |
| Fuzzing | cargo-fuzz with libfuzzer-sys | MIT/Apache-2.0 |
| Packages | MSI: msitools `wixl` (build tool, LGPL-2.1, not shipped) [To verify: service install support]; PKG: `pkgbuild` and `productbuild`; DEB: cargo-deb; RPM: cargo-generate-rpm | — |
| Release | GitHub Actions, `actions/attest-build-provenance`, Sigstore | — |
| Advisories | OSV data with osv-scanner | Apache-2.0 |
| Standards | OpenID Connect, OAuth 2.0 introspection, ACME and ARI, RFC 2136, RFC 3161, Sigstore and TUF, SLSA, CycloneDX, JSON Schema, WCAG 2.2, OCI, Compose, mDNS | — |

- **TEC-1.1.** No tool with a fee or a paid licence is used, for any use [Maintainer, decision 30].

## TEC-2 Approved on condition

| Choice | Condition | Alternative |
|---|---|---|
| Sigstore verifier: sigstore-rs | Passes the sigstore-conformance suite for bundles v0.3 with attestations, offline, on every platform, in 0.1.0 | The official `cosign` program or a verifier built on sigstore-go, shipped and verified as a module program (RDM-3.3) |
| mdns-sd | Only where no system responder runs; coexistence tested in 0.2.0 | The router assistant (NET-2.6) |
| jsonschema | Limited to the delivery check | Hand-written checks of the schema |
| Pocket ID | Passes IDP-5, with a Windows program [To verify] | Rauthy, its licence and Windows program confirmed first |

## TEC-3 Crates allowed to use `unsafe`

| Crate | Door |
|---|---|
| `ornis-windows` | Service host, job objects, file permissions, certificate store, HTTP.sys reservations, DNS service registration |
| `ornis-macos` | Trust settings, mDNSResponder registration |

## TEC-4 Licences

- **TEC-4.1.** Linked into a shipped program: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC,
  Unicode-3.0; and OpenSSL for aws-lc only, as in Ceyx. Typefaces: OFL-1.1. Build and test tools,
  not shipped: also MPL-2.0 and LGPL-2.1. Checked in CI.
- **TEC-4.2.** The bundled provider is a packaged program, not linked; its licence is stated in the
  notices of `ornis`.
