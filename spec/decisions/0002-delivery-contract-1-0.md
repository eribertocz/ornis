# 0002 — The technical choices of C6 1.0

**Date:** 2026-12-19 · **Decided by:** specification author (technical, FLU-11.1)

## Context

The architecture fixes what C6 requires (twelve requirements) and leaves the formats to this
specification. What the modules publish today was read in their release workflows on
2026-12-19: Mergus names archives by compiler target (`x86_64-unknown-linux-musl`) and signs with
keyless Sigstore signatures; Accipiter and Ceyx sign build provenance held in GitHub's attestation
service and build Linux programs against the GNU C library; Menura publishes no program.

## Decisions and reasons

| Choice | Decision | Reason |
|---|---|---|
| Platform names | `linux-x86-64`, `macos-arm64`, … | Readable by a person choosing a download; Accipiter already uses them. Compiler targets differ for the same platform (musl or GNU) |
| Linux C library | GNU C library 2.34 or later, or static | One archive runs on the oldest supported systems of the large distributions; musl static programs meet it unchanged |
| Archive formats | `.tar.gz` and `.zip` | What every module already produces; readable without extra tools on each system |
| Signature | One Sigstore bundle per file, holding SLSA build provenance, attached to the release | One file gives both the signature and the provenance; it is what both current methods already produce or can produce; it verifies without GitHub's attestation service, so an installation in a closed network can check its files |
| Bill of materials | CycloneDX 1.5 or later, JSON | All modules already produce CycloneDX |
| Release sheet | JSON with a JSON Schema | Machine-readable on every platform; the schema lets each module check its sheet before publishing |
| Configuration | TOML, secrets by file reference | Every module already reads TOML and refuses secrets as values |
| Logs | JSON Lines; services on standard output, tools on standard error | Tools already print their result on standard output (for example `--json`), so logs there would mix with it |
| Health | `/healthz` and `/readyz` | Accipiter and Ceyx already answer them |
| Version ranges | Explicit comparators only | One meaning in every language; no implicit caret rule to misread |

## Consequences

Accipiter and Ceyx keep their signing workflow and attach the bundle it writes; Mergus moves
from a plain signature to a provenance bundle; every module renames its files and adds the
release sheet. The requests are in `spec/requests/c6-1.0.md`.
