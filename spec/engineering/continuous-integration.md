# Continuous integration

## Purpose

What CI checks on every pull request and on `main`. The workflow files are written by
implementers, in issues; this file is what they must do.

## Depends on

[`development-workflow.md`](development-workflow.md), [`standards.md`](standards.md).

## CIN-1 Checks on every pull request

| Check | What it verifies | Rule |
|---|---|---|
| `branch` | The branch name has the form of FLU-3.3 | FLU-3.3 |
| `scope` | A `spec/` branch changes only the specification scope; an `issue-` branch only files outside it | FLU-5.3 |
| `co-author` | Every commit of an agent has the `Co-Authored-By` trailer | FLU-3.4 |
| `label` | The linked issue has exactly one of `spec` and `impl` | FLU-4.1 |
| `language` | No text outside English in files and commit messages, by a list of common words of other languages | FLU-10.1 |
| `index` | `python3 scripts/build_index.py --check` passes: the index is current, no rule identifier is defined twice | CNV-2.1 |
| `examples` | Every file under `spec/contracts/examples/` is valid against its schema | DLV-5.1 |
| `format`, `lint`, `test` | Formatting, lints with warnings as errors, and every test, on every required platform of DLV-2.2 | ENG |
| `size` | Size limits of ENG-1.3 | ENG-1.3 |
| `dependencies` | Every dependency is approved in `deny.toml`; licenses and advisories pass | ENG-1.5 |
| `messages` | Spanish and English catalogs have the same keys; no text literal in code | ENG-1.9 |
| `tokens` | No literal color, size, typeface or duration in the console | ENG-1.12 |
| `accessibility` | An automated WCAG 2.2 AA check of every console screen, at 320 px and at 1280 px | ENG-1.13 |
| `browser-dependencies` | Every console dependency is approved in `browser-dependencies.toml` | ENG-1.11 |
| `rule-coverage` | Every rule of kind `test` or `ci-check` in the version's coverage file has a test whose name contains its identifier | TST-1.2 |
| `references` | Every rule identifier cited in `spec/` is defined, or is marked as another module's | CNV-2.1 |
| `agent-settings` | A fixed list of commands is denied, and another allowed, by `.claude/settings.json` | FLU-5.2 |
| `unsafe` | `unsafe` only in the crates of TEC-3, each block with `// SAFETY:` | ENG-1.2 |
| `fuzz` | Every fuzz target runs its time budget | TST-2 |
| `reproducible` | Program binaries built twice from the same commit are byte-identical | CIN-2.3 |
| `glibc` | No Linux program of `ornis` needs a glibc symbol above 2.34; macOS minimum 14 | DLV-2.3 |

- **CIN-1.1.** `just check` runs the same checks locally and prints one line per check, with the
  detail only of what fails.
- **CIN-1.2.** A required check is never made optional or skipped to merge (FLU-9.2).
- **CIN-1.3.** Third-party actions are pinned by full commit, with the version in a comment.
- **CIN-1.4.** **What is downloaded is known before.** A program or a package of another that a workflow, a script or a test downloads has its exact version, its address and its SHA-256 in this
  repository, by itself or in the lock file of its language. It is compared before anything opens or starts it, and the workflow stops when it differs. Beside each value written by hand the
  repository says where it was taken from, and whether the signature of that origin was verified, by which signer and on which day. A publisher that signs nothing is written so: its program is used
  only in tests, and never to build what is released. In 0.3.0 this holds for every pin and for every tool of the release workflow; from 0.5.0, for every workflow [Maintainer, decision 87].
  What the image of the runner already brings is not a download. Two origins are checked by their own installer, and need no SHA-256 here:
  - the packages of the system that `apt` installs from the archive of Ubuntu: `apt` verifies its signature, and the archive withdraws old versions, so a pinned one would stop CI. No step turns that
    verification off. A package that is downloaded by its address, without `apt`, follows the rule above;
  - the tools that `cargo install` brings from crates.io, with their exact version and `--locked`: a published version never changes there, and Cargo compares the tool with the index and each of its
    dependencies with its `Cargo.lock`.

## CIN-2 Releasing a version of `ornis`

- **CIN-2.1.** **Only the maintainer releases.** A version is born when the maintainer creates
  the tag `vX.Y.Z` on a commit of `main`. No workflow creates tags, and agents are denied that
  command (FLU-5.2).
- **CIN-2.2.** **Conditions.** Before tagging: every gate of the version green on that commit
  (RDM-3); the neighbor versions the version needs published and admitted (RDM-2.7); the release
  notes written (RDM-4.9); the roadmap row of the version listing exactly what ships (RDM-4.10).
- **CIN-2.3.** **What the release workflow does,** triggered by the tag, without agents:
  1. it checks that the tag points to a commit of `main` with every check green and matches the
     version in `Cargo.toml`; otherwise it fails and publishes nothing;
  2. it builds the programs for every required platform of DLV-2.2, reproducibly, with
     `--locked`;
  3. it builds, from those same programs and never rebuilt: the installer of each system, the
     container images of `ornis` (INS-4.14, NET-4.7) and the packages of the row (INS-1.10);
  4. it generates the bill of materials (CycloneDX) and the signed provenance of every file, in
     the one signing method of C6 (DLV-4), and the release sheet (DLV-5);
  5. it runs `ornis-delivery check` on its own files and fails on any finding;
  6. it runs the tests of the row with those files (CMP-4.4) and fails on any failure;
  7. it attaches every file, the SHA-256 sums, every contract schema, the compatibility table
     (CMP-7.1), the results of C2 (XMC-1.6), the chain of UPG-2.5 and the measured sizing table.
- **CIN-2.4.** If any step fails, nothing partial is attached: the release stays without files
  and is corrected with a new patch version. A published tag is never moved or reused.
- **CIN-2.5.** **Verification by whoever installs.** `docs/verify-a-release.md` explains how to
  check a file of the release with `ornis-delivery` and with its SHA-256 sum, without the
  network.
- **CIN-2.6.** **Operating-system signature.** No signature is ever paid for. The Windows
  installer is signed through a free signing program for open-source projects when one has
  admitted `ornis`; otherwise, and on macOS, the installer ships without that signature and the
  installation guide shows the exact steps and the warning the person will see.

## CIN-3 Watching the modules

- **CIN-3.1.** A scheduled workflow, at least daily, lists the new published releases of every
  module, runs `ornis-delivery check --release` on each and opens an issue labelled
  `cross-module` with the report. It writes nothing outside this repository. The modules are the
  five of CMP-6, without `ornis`, whose own release workflow runs the check (DLV-14.16). A release
  is every published release that is not a draft, pre-releases included, so the first run checks
  the releases published before. The issue is titled `Delivery check: <module> <version>`, for
  example `Delivery check: ceyx 0.2.0`; a release is already checked when an issue of that exact
  title exists, open or closed. Its body holds the exit code, the lines of standard output in a
  code block, and the report in a `json` code block.
- **CIN-3.2.** The same workflow runs the comparison of CMP-5.2.
- **CIN-3.3.** The same workflow validates `spec/platform/dependencies.json` against its schema,
  computes the light of every row for the date of the day (DEP-2), and rewrites the description
  of the issue `Platform dependencies` (DEP-3.1), with the runs running and waiting in each
  repository of the platform (DEP-4.4). It writes nothing outside this repository.
