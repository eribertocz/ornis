# Delivery contract C6: scope, platforms, file names and verification

## Purpose

C6 is the way every module delivers each release that `ornis` installs. This file states what
C6 is, how its versions change, which modules deliver as a service and which as a tool, the one
platform list of the whole platform, the names of the release files, and how every release file
is verified. The release sheet, the run-time requirements and the contract checker are in the
other files of this directory. What a module publishes for one version under these rules is its
**package**: the release files of DLV-3. This is **C6 version 1.0**.

## Depends on

[`release-sheet.md`](release-sheet.md), [`runtime.md`](runtime.md), [`check.md`](check.md),
[`../02-principles.md`](../02-principles.md) (PRI-1, PRI-9, PRI-12).

## DLV-1 Scope, versions and kinds of delivery

- **DLV-1.1.** C6 governs only the boundary of a module: what each release publishes, how it is
  verified, configured, started, stopped, checked for health, backed up, restored and upgraded,
  how it uses identity and how it reports security faults. It MUST NOT be read as a rule about
  a module's language, internal design or release rhythm (PRI-1).
- **DLV-1.2.** C6 governs only what `ornis` installs. A module that is also delivered as a
  library to another module (Menura inside Accipiter) keeps that delivery unchanged; C6 governs
  only its installable program.
- **DLV-1.3.** C6 has a version `MAJOR.MINOR`. A minor version only adds optional requirements
  (SHOULD or MAY) and optional fields. A new mandatory requirement, or the removal or change of
  a mandatory field, is a new major version.
- **DLV-1.4.** A requirement that will become mandatory MUST first appear, marked "announced",
  in a minor version of the current major version, and MUST be sent to every module as a request
  (`requests/`). The major version that makes it mandatory is published at least 90 days
  [Default] after that minor version, and `ornis` keeps accepting packages that meet the previous
  major version for at least 90 days [Default] more.
- **DLV-1.5.** Every release declares, in its release sheet, the one C6 version it meets
  (DLV-5). A release meets C6 `X.Y` when it meets every mandatory requirement of `X.Y`.
- **DLV-1.6.** `ornis` asks a module for something only through C6: a new need first enters a
  version of C6, then becomes a request (PRI-12). A disagreement between `ornis` and a module is
  settled by the maintainer, with the recommendation of both specification authors.
- **DLV-1.7.** Every module delivers as one of two kinds, declared in its release sheet:

| Kind | Meaning | Modules |
|---|---|---|
| `service` | Runs without stopping and answers requests | Accipiter, Ceyx, Nucifraga |
| `tool` | Runs, does its work and ends | Mergus, the Menura program |

- **DLV-1.8.** Which requirement applies to which kind:

| # | Requirement | Rules | `service` | `tool` |
|---|---|---|---|---|
| 1 | Platform list | DLV-2 | Yes | Yes |
| 2 | File names | DLV-3 | Yes | Yes |
| 3 | Checksums, signature and provenance, bill of materials | DLV-4 | Yes | Yes |
| 4 | Release sheet | DLV-5 | Yes | Yes |
| 5 | Configuration by file | DLV-6 | Yes | Yes, if it has configuration |
| 6 | Start, stop and logs | DLV-7 | Yes | Start and logs |
| 7 | Health addresses | DLV-8 | Yes | No: documented exit codes (DLV-7.6) |
| 8 | Declared state | DLV-9 | Yes | Yes |
| 9 | Backup and restore | DLV-10 | Yes | Yes, if it keeps durable state |
| 10 | Upgrade | DLV-11 | Yes | Yes |
| 11 | Identity | DLV-12 | Yes | Yes, if it serves persons |
| 12 | Security advisories | DLV-13 | Yes | Yes |
| 13 | Container image | DLV-2.5, DLV-3.3 | Yes | Yes, if run in the server door |

- **DLV-1.9.** A module that has no release yet (Nucifraga) MUST meet C6 from its first release.
- **DLV-1.10.** The bundled identity provider is not a module. `ornis` packages it itself and C6
  does not apply to it.

## DLV-2 Platforms

- **DLV-2.1.** There is one platform list for the whole platform. Every release MUST publish one
  archive for every platform that the C6 version it declares requires. A release MAY publish
  archives for more platforms; `ornis` ignores them.
- **DLV-2.2.** Platforms of C6 1.0 (approved by the maintainer on 2026-12-19):

| Identifier | System and processor | C6 1.0 | Reference systems (oldest supported) |
|---|---|---|---|
| `linux-x86-64` | Linux on 64-bit x86 | Required | Ubuntu 22.04, Debian 12, Red Hat Enterprise Linux 9 |
| `linux-arm64` | Linux on 64-bit ARM | Recommended (SHOULD). Announced: required in C6 2.0 (DLV-1.4) | Same as `linux-x86-64` |
| `macos-x86-64` | macOS on Intel | Required. Announced: recommended in C6 2.0, published before August 2027 (DLV-1.4) | macOS 14 |
| `macos-arm64` | macOS on Apple silicon | Required | macOS 14 |
| `windows-x86-64` | Windows on 64-bit x86 | Required | Windows 11, Windows Server 2022 |

- **DLV-2.2a.** Reference systems are chosen among those that still receive security fixes from
  their maker [Maintainer, decision 37].
- **DLV-2.3.** A program MUST run on a fresh, minimal installation of every reference system of
  its platform, with no package added. For Linux this means the GNU C library 2.34 or later and
  the libraries a minimal installation already has; a statically linked program meets this rule.
  A program built on a newer system than the oldest reference system usually does not.
- **DLV-2.4.** A program MUST NOT need anything outside its archive to run: no interpreter, no
  runtime environment, no container engine and no package of the system beyond DLV-2.3. What a
  program embeds (an interpreter, an engine, an extension) is inside its archive.
- **DLV-2.5.** **Requirement 13: container image.** A `service`, and a `tool` with
  `commands.serve`, MUST publish an OCI image for `linux-x86-64`, and for `linux-arm64` whenever
  it publishes that archive (DLV-3.3). The image holds at `files[].program_path` the same program,
  byte for byte, as the archive of that platform; runs as `files[].user`, which is not root; holds
  `commands.probe`; reads the same configuration file (DLV-6); and writes only in the places of
  `state` (DLV-9), declared as volumes. `ornis` never rebuilds an image (PRI-1).

## DLV-3 File names

- **DLV-3.1.** `<version>` is the version of the release in Semantic Versioning 2.0, without a
  leading `v`. `<platform>` is an identifier of DLV-2.2. `<module>` is the lower-case module
  name (CNV-3.3), or `ornis` for the release of `ornis` itself (DLV-14.16).
- **DLV-3.2.** The release files that C6 names are exactly these:

| File | Count | Content |
|---|---|---|
| `<module>-<version>-<platform>.tar.gz` | One per Linux or macOS platform | The archive: gzip-compressed tar |
| `<module>-<version>-<platform>.zip` | One per Windows platform | The archive: zip |
| `<module>-<version>-<platform>.cdx.json` | One per archive | Its bill of materials (DLV-4.5) |
| `<module>-<version>-release.json` | One | The release sheet (DLV-5) |
| `<module>-<version>-sha256sums.txt` | One | The checksums (DLV-4.1) |
| `<file>.sigstore.json` | One per file above | The signature and provenance of `<file>` (DLV-4.2) |

- **DLV-3.3.** Image files, required by DLV-2.5: `<module>-<version>-<platform>.oci.tar`, an
  OCI image layout archive of a Linux platform; the same image is also pushed to the module's
  public registry under the tag `<version>`. When present it is listed in the release sheet,
  in the checksums and has its own signature, like any file of DLV-3.2.
- **DLV-3.4.** A release MAY attach other files (contracts, schemas, guides). Their names MUST
  NOT end in `.tar.gz`, `.zip`, `.cdx.json`, `.oci.tar`, `-release.json` or `-sha256sums.txt`,
  so that no attached file can be taken for a file of DLV-3.2 or DLV-3.3. `ornis` ignores them
  unless the release sheet names them.
- **DLV-3.5.** An archive holds its files at its root, without an enclosing directory. It MUST
  hold the programs of the release sheet, the license of the module and the notices of the
  third-party components it contains. It MUST NOT hold absolute paths, paths with `..`, or links
  that point outside the archive. The license is the regular file `LICENSE` and the notices the
  regular file `NOTICES`, both at the root, with exactly these names: no extension and no other
  case. An archive may hold other license files besides them.
- **DLV-3.6.** A program is named `<module>` or `<module>-<suffix>` (for example `accipiter` and
  `accipiter-worker`, and `ornis-delivery` for `ornis`), with `.exe` on Windows. Its name is the same on every platform, apart from
  `.exe`.
- **DLV-3.7.** **Links in an image.** DLV-3.5 is about archives. In a layer of an image, a link may be absolute, or go up beyond the
  root, because a container reads it from the root of the image; the check never follows nor creates it. The path of an
  entry keeps the limits of DLV-3.5. The program is a regular file, and no part of `files[].program_path` is a link, in the tree
  that all the layers give together: a layer that puts a link, a file or a whiteout in the place of a folder of that path hides
  what the layers below hold there. Otherwise `ORN_DLV_IMAGE_MISMATCH`.
- **DLV-3.8.** **What the check reads is what runs.** Two programs can read one file in two ways, so the check refuses whatever has more than one
  reading; it never imitates an engine. Each of these is `ORN_DLV_IMAGE_MISMATCH` in an image:
  1. **Through a link.** An entry whose path passes through a symbolic link of its own layer or of a layer below, wherever the link leads and wherever the
     entry would land. Once an entry of the path of the link itself has replaced it, or a whiteout has removed it, it no longer counts.
     A hard link is an entry too: its target is a regular file of the same layer, already read, and no link is on the way to it.
  2. **Digests.** A manifest, configuration or layer without the size and the SHA-256 of its descriptor, or a layer that, decompressed, has not that of its `diff_ids`
     entry; as many `diff_ids` as layers.
  3. **JSON.** In the index, the manifest or the configuration, a key given twice in one object, or one that differs only in letter case from a key that
     the format defines there. The keys that the author of the image chooses (annotations, labels, volumes, ports) are only not given twice.
  4. **The layout.** A file given twice in the archive of the image.
- **DLV-3.9.** **One reading of a tar.** A tar, of an archive or of a layer, has only entries that every reader understands alike. It is refused, with
  `ORN_DLV_ARCHIVE_UNSAFE` in an archive and `ORN_DLV_IMAGE_MISMATCH` in a layer, when it holds:
  1. a header, extended ones included, whose magic and version are not those of POSIX (`ustar`, a zero byte, `00`) or of GNU (`ustar`, two spaces, a zero byte);
  2. a path, a link target or a size given twice for one entry by extended headers or long names, an empty one, or one with a zero byte inside;
  3. a sparse file in any form, the `GNU.sparse` records included, or a global extended header with a path, a link target or a size;
  4. a size other than zero in a link, a folder or a device; or a name that ends in `/` in an entry that is not a folder;
  5. a byte other than zero after its first empty block.

## DLV-4 Verification of every release file

- **DLV-4.1.** **Checksums.** The checksums file lists every other release file of DLV-3.2 and
  DLV-3.3, the release sheet included, except itself and the `.sigstore.json` files: one line per file, the lower-case hexadecimal
  SHA-256 of the file, two spaces and the file name, sorted by file name in byte order, each
  line ending with a line feed. This is the output format of `sha256sum`. It MAY also list
  other attached files of DLV-3.4, in the same format and order; the check verifies the hash of
  each one that is present.
- **DLV-4.2.** **One signature method for all modules.** Every file of DLV-3.2 and DLV-3.3,
  the checksums file and the release sheet included, MUST have its signature file
  `<file>.sigstore.json`: a Sigstore bundle holding a signed in-toto statement whose predicate
  is SLSA Provenance version 1 and whose only subject is that file, by name and SHA-256. The
  signature MUST be keyless, made with the identity of the module's release workflow running in
  GitHub Actions for the tag `v<version>`, and recorded in the public Sigstore transparency log.
  The signature and the provenance are therefore one file. Any tool that writes such a
  bundle meets the rule. A signature made with a private signing service, which is what the
  hosting platform's own attestation gives a private repository, does not: a module in a private
  repository signs with the public Sigstore service directly, and accepts that the name of its
  repository and of its release workflow appear in the public log.
- **DLV-4.3.** The signing identity is the repository of the module, the path of its release
  workflow and the tag. `ornis` accepts only the identity it holds for each module
  (`platform/compatibility-table.md`, CMP-6); a module that moves its release workflow to another
  path tells `ornis` first, through the maintainer, and is accepted only once `ornis` records the
  new path.
- **DLV-4.4.** No other signature counts for `ornis`: not a signature stored only in GitHub's
  attestation service, not a key in the repository, not a checksum without a signature. A module
  MAY publish other signatures in addition.
- **DLV-4.5.** **Bill of materials.** Each archive has a CycloneDX bill of materials in JSON,
  specification version 1.5 or later. It describes the programs of the archive and every
  component compiled or embedded into them, each with its name, its version, its license as an
  SPDX expression and, when one exists, its package URL. Every component of `components`,
  nested ones included, carries at least one license, each one either `expression` or
  `license.id`, read as an SPDX expression; `license.name` alone is not one. A program is
  described when a component of `components` has its name. The component of
  `metadata.component`, the module itself, needs no license there.
- **DLV-4.6.** The files of a release MUST NOT change after it is published. A correction is a
  new release.

## Test cases

| # | Case | Expected result | Rule |
|---|---|---|---|
| 1 | A release whose sheet declares C6 `1.0` and that has archives for the four required platforms only | Meets DLV-2 | DLV-2.1, DLV-2.2 |
| 2 | The same release without `windows-x86-64` | `ORN_DLV_MISSING_PLATFORM` naming `windows-x86-64` | DLV-2.1 |
| 3 | An extra archive for `linux-arm64` | Accepted; no finding | DLV-2.1 |
| 4 | An archive named `mergus-0.8.0-x86_64-unknown-linux-musl.tar.gz` | `ORN_DLV_FILE_NAME` | DLV-3.2 |
| 5 | A file `accipiter-0.5.0-freebsd-x86-64.tar.gz` attached | `ORN_DLV_FILE_NAME`: it ends in `.tar.gz` and `freebsd-x86-64` is not a platform of DLV-2.2 | DLV-3.4 |
| 5b | A file `accipiter-0.5.0-openapi.yaml` attached and not named by the sheet | Ignored; no finding | DLV-3.4 |
| 6 | An archive with an enclosing directory `ceyx-0.2.0/` | `ORN_DLV_ARCHIVE_LAYOUT` | DLV-3.5 |
| 7 | An archive entry `../etc/passwd`, or a link to `/usr/bin` | `ORN_DLV_ARCHIVE_UNSAFE`; nothing is extracted | DLV-3.5 |
| 7b | A layer with a link to `/usr/share/zoneinfo/UTC`, and one with a link `../../../etc/x` at the root | Accepted; no finding | DLV-3.7 |
| 7c | A layer with an entry `../x`, and with one `/x` | `ORN_DLV_ARCHIVE_UNSAFE` | DLV-3.7 |
| 7d | The right program in one layer, and in the next one a link, a file or a whiteout in the place of `usr` or of `usr/local` | `ORN_DLV_IMAGE_MISMATCH` | DLV-3.7 |
| 7e | A layer with a link `alias` to `usr`, and in the next one a file `alias/local/bin/accipiter`; the same with a link in `/opt` that leads there in two steps | `ORN_DLV_IMAGE_MISMATCH` | DLV-3.8 |
| 7f | A layer with a link `lib` to `usr/lib`, and in the next one a file `lib/x`; the same with a folder `lib` before `lib/x` | `ORN_DLV_IMAGE_MISMATCH`; the second, accepted | DLV-3.8 |
| 7g | A file under a link that leads to itself; a file `a/local/bin/accipiter` with `x` a link to `/opt/deep` and `a` one to `x/../usr` | `ORN_DLV_IMAGE_MISMATCH`; the check ends | DLV-3.8 |
| 7h | One byte changed in a manifest, in a configuration, in a layer, and in one entry of `diff_ids`; one entry of `diff_ids` too many, and one too few | `ORN_DLV_IMAGE_MISMATCH` each time | DLV-3.8 |
| 7i | A manifest with `layers` and `Layers`; a configuration with `rootfs` twice; one with `config` and `Config`; one with two labels that differ in letter case | `ORN_DLV_IMAGE_MISMATCH`; the last, accepted | DLV-3.8 |
| 7j | An image whose archive holds `index.json` twice | `ORN_DLV_IMAGE_MISMATCH` | DLV-3.8 |
| 7k | A hard link to a file of a layer below, to a symbolic link, and through a link | `ORN_DLV_IMAGE_MISMATCH` each time | DLV-3.8 |
| 7l | One tar for each thing that DLV-3.9 names, each one with a program that the check and another reader would see at different paths, as a layer and as an archive | `ORN_DLV_IMAGE_MISMATCH` and `ORN_DLV_ARCHIVE_UNSAFE` | DLV-3.9 |
| 7m | Layers written by the usual tools, in both formats: long names, a global header with a comment, extended attributes, `./` before each name, padding of zeros | Accepted; no finding | DLV-3.9 |
| 8 | A checksums file with upper-case digits or unsorted lines | `ORN_DLV_CHECKSUMS_FORMAT` | DLV-4.1 |
| 9 | One archive whose SHA-256 differs from its line | `ORN_DLV_CHECKSUM_MISMATCH` naming the file | DLV-4.1 |
| 10 | An archive without `.sigstore.json` | `ORN_DLV_SIGNATURE_MISSING` | DLV-4.2 |
| 11 | A bundle signed by another repository's workflow | `ORN_DLV_SIGNER_UNEXPECTED` | DLV-4.3 |
| 12 | A bundle whose subject digest is another file's | `ORN_DLV_SIGNATURE_INVALID` | DLV-4.2 |
| 13 | A bundle signed for the tag `v0.4.0` on a release `0.4.1` | `ORN_DLV_SIGNER_UNEXPECTED` | DLV-4.2, DLV-4.3 |
| 14 | A bill of materials in CycloneDX 1.4 | `ORN_DLV_BOM_INVALID` | DLV-4.5 |
| 15 | A bill of materials whose component has no license | `ORN_DLV_BOM_INVALID` naming the component | DLV-4.5 |
| 16 | An archive with `LICENSE` and without `NOTICES` | `ORN_DLV_ARCHIVE_LAYOUT` | DLV-3.5 |
| 17 | An archive with `LICENSE.txt` and `NOTICES`, without `LICENSE` | `ORN_DLV_ARCHIVE_LAYOUT` | DLV-3.5 |
| 18 | A bill of materials whose component has only `license.name` | `ORN_DLV_BOM_INVALID` naming the component | DLV-4.5 |

## Open verification

- Reference systems of DLV-2.2 for macOS and Windows: confirm against what the four published
  modules support today, before C6 1.0 is sent. [To verify]
- DLV-4.2: prove with a real release, in the first version of the contract checker, that the
  bundle a public repository's provenance action writes verifies offline with the public
  Sigstore trusted root only. The documentation of both tools says so; no test was run.
  [To verify]
