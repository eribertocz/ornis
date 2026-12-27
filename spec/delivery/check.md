# Delivery contract C6: the contract checker

## Purpose

The contract checker is the program `ornis` publishes so that C6 is checked by a tool, not by
eye. Each module runs it in its own release workflow; `ornis` runs it again on every published
release. It checks the release files only: it never runs a module's program. What a program
does once running is checked by `ornis` when it admits a release into the compatibility table
(CMP-3).

## Depends on

[`contract.md`](contract.md), [`release-sheet.md`](release-sheet.md),
[`../platform/compatibility-table.md`](../platform/compatibility-table.md) (CMP-6).

## DLV-14 The contract checker

- **DLV-14.1.** `ornis` publishes the delivery check as the program `ornis-delivery`, in every
  `ornis` release, for every required platform of DLV-2.2, itself delivered as C6 requires
  (signed, with its bill of materials).
- **DLV-14.2.** `ornis-delivery check <directory>` checks the release files found in a local
  directory. `ornis-delivery check --release <module> <version>` downloads the files of that
  published release first. Nothing else is read from the network: signatures are verified with
  the proof of inclusion inside each bundle and the Sigstore trust material of DLV-14.10, so the
  check works in a closed network. With `--release`, the list of the files comes from
  `https://api.github.com/repos/<owner>/<module>/releases/tags/v<version>`, and each listed file
  is downloaded from `https://github.com/<owner>/<module>/releases/download/v<version>/<file>`,
  following its redirect to `objects.githubusercontent.com` or
  `release-assets.githubusercontent.com` only. A file the sheet lists that the release does not
  list is `ORN_DLV_FILE_MISSING`; a listed file that cannot be downloaded, or a failed listing,
  is `ORN_DLV_CHECK_INCOMPLETE` (DLV-14.7).
- **DLV-14.3.** The check runs every rule of DLV-2 to DLV-5 that can be decided from the files,
  for the C6 version the sheet declares. A sheet that declares a C6 version the check does not
  know is `ORN_DLV_CONTRACT_UNKNOWN`, and nothing else is checked.
- **DLV-14.4.** Archives are read without being extracted to disk; an unsafe entry (DLV-3.5) is
  reported and never written.
- **DLV-14.5.** The check writes to standard output one line per rule group checked (`ok` or
  `failed`, then the group). The groups are the rule families of C6, in this order: `DLV-2`,
  `DLV-3`, `DLV-4`, `DLV-5` and `DLV-14`; a group is `failed` when a finding carries one of its
  rules, for example `failed DLV-4`. A finding whose rule is in none of these groups (only a
  sheet finding can carry one, such as `DLV-6.6` or `DLV-9.6`) counts in `DLV-5`. Then, with `--report <file>`, a JSON report: the module, the version,
  the C6 version, and the list of findings, each with its `code`, the `rule`, the `file` and, for
  the sheet, a JSON Pointer `location`. Findings are sorted by file, then rule, then location.
  Its form is `spec/contracts/schemas/delivery-report-1.schema.json`:
  - the top-level keys are `module`, `version`, `delivery_contract` (the names of the release
    sheet) and `findings`; each one is `null` when the sheet does not give a valid value;
  - each finding has the keys `code`, `rule`, `file` and `location`, in that order; `location`
    is left out when there is none; `file` is the name of the file the finding is about, the
    expected name when the file is missing; the expected name of a missing sheet takes the
    module and version of the first release file or signature, in byte order of names; when no
    file gives the module and the version, the
    expected name of the sheet is `<module>-<version>-release.json`, literally;
  - a finding carries one rule: the rule its failing check verifies, even when the code is
    shared by two rules;
  - sorting compares the bytes of the UTF-8 text, as the checksums file does (DLV-4.1); a
    finding without a location comes before those with one;
  - the file is UTF-8, keys in the order above, two-space indentation, non-ASCII characters
    not escaped, and one final newline.
- **DLV-14.6.** The same files give the same report, byte for byte, on every platform: the report
  holds no time, no path of the machine and no random value.
- **DLV-14.7.** Exit code 0: the release meets the declared C6 version. 1: at least one finding.
  2: the check could not be completed (a file could not be read or downloaded); the report then holds `ORN_DLV_CHECK_INCOMPLETE` and the release is
  treated as not meeting C6. An archive that cannot be read in its format, and a Linux program
  whose symbol versions cannot be read (not an ELF file, or a broken one), are also
  `ORN_DLV_CHECK_INCOMPLETE`, naming that file. So are an image layout archive that is not a tar
  or holds invalid JSON, and a layer of an unsupported media type; a manifest or a blob that the
  sheet names and the image lacks is `ORN_DLV_IMAGE_MISMATCH` (DLV-2.5).
- **DLV-14.13.** **Before the check.** Invalid arguments (an unknown command or option, a module
  name that is not one of DLV-3.6, a version that is not `MAJOR.MINOR.PATCH`) exit 2 with nothing
  on standard output and no report; standard error holds only the three synopses
  `ornis-delivery check <directory> [--report <file>]`,
  `ornis-delivery check --release <module> <version> [--report <file>]` and
  `ornis-delivery --version` (DLV-14.16), in this order. A directory that cannot be listed exits
  2 after the lines, with one `ORN_DLV_CHECK_INCOMPLETE` naming
  `<module>-<version>-release.json`. A report that cannot be written exits 2 after the lines.
- **DLV-14.14.** **Without a sheet, or with a sheet that disagrees.** Without a sheet, only
  `ORN_DLV_SHEET_MISSING` is reported: no C6 version is declared, so nothing else is checked, as
  with `ORN_DLV_CONTRACT_UNKNOWN`. With several sheets, the first in byte order of names is the
  sheet. The name of the sheet gives the module and the version of the release: a `module`,
  `version` or `source.tag` (which is `v<version>`) of the sheet that disagrees with it is
  `ORN_DLV_VERSION_MISMATCH` under DLV-5.3 at that location, and any other release file or
  signature named for another module or version is `ORN_DLV_VERSION_MISMATCH` naming that file,
  and is not checked further. Without the checksums file, `ORN_DLV_FILE_MISSING` under DLV-4.1
  names the expected `<module>-<version>-sha256sums.txt`. `files[].size` is not checked in C6
  1.0: the SHA-256 decides (DLV-5.4).
- **DLV-14.15.** **The download of `--release`.** Requests carry the user agent
  `ornis-delivery/<version of ornis>` and go directly to the hosts of CFG-3 row 2, never through
  a proxy, in 0.1.0. The files are written in a new directory under the system's temporary
  directory, removed when the check ends.
- **DLV-14.16.** **The release of `ornis` is checked like a module's.** `ornis` delivers its own
  release under C6 as a `tool`, with the name `ornis` in the place of `<module>` (DLV-3.1,
  DLV-3.6), so that its release workflow runs this check on its own files (CIN-2.3) and
  `check --release ornis <version>` is valid. `ornis` is not a module of the platform: it is never
  in `accepts[].module`, and no rule written for the modules applies to it unless it names
  `ornis`. `ornis-delivery --version` prints the one line `ornis-delivery <version>` on standard
  output and exits 0. The release sheet of `ornis` holds: `kind` `tool`; `platforms` every
  platform of DLV-2.2; `programs` `ornis-delivery` with the role `main` and `ornis-sigstore` with
  the role `helper` (TEC-5.4), and in every version `0.2.y` and no other,
  `ornis-practical-test` with the role `helper` (PRT-2.1); `commands.version` `["--version"]`;
  `configuration` `null`;
  `exit_codes` 0 `The release meets the declared C6 version`, 1 `The release has at least one
  finding`, 2 `The check could not be completed, or the arguments are invalid` (DLV-14.7,
  DLV-14.13); `state` and `accepts` empty; `backup.method` `none`; `upgrade` with
  `reads_state_from` `>=0.0.0` (it has no state), `migration` `none`, `downgrade` `supported` and
  `configuration_changes` empty; `provides` empty; `resources` with `memory_mib` 256 and
  `disk_mib` 4096 (the download of one module release); `identity` `null`; `advisories`
  `<source.repository>/security/advisories`.
- **DLV-14.8.** A module MUST run the delivery check on its release files in its release
  workflow, before publishing them, with the latest `ornis` release that knows its declared C6
  version. Whether a failure stops its own publication is the module's decision (PRI-1); a
  release that fails does not enter Ornis (PRI-9).
- **DLV-14.9.** `ornis` runs the check again on every published release of a module, with the
  identities of CMP-6. Its result, not the module's, decides admission.
- **DLV-14.10.** **Trust material.** `ornis-delivery` and `ornis` embed the Sigstore TUF root.
  Every release of `ornis`, and every offline package, carries the TUF metadata and the
  `trusted_root.json` current at its build, verified against the embedded root without network.
  A certificate is checked at every time a trusted observer gives for the signature: the time
  integrated in the transparency log, when the log entry carries a signed entry timestamp, and
  the time of each RFC 3161 time stamp the bundle holds, verified against the time stamp
  authorities of `trusted_root.json`. It is never checked against the current clock, and a bundle
  with neither time is refused with `ORN_DLV_SIGNATURE_INVALID`. The TUF metadata is verified for its signatures, thresholds, versions and the
  length and hashes of `trusted_root.json`. Its expiry is checked against the build time of the
  program (the time of the commit built, embedded reproducibly), not against the current clock, so
  a release keeps verifying with the trust material it was built with. Newer trust material comes
  with a newer release of `ornis`. There is no way to skip verification.
- **DLV-14.11.** **Limits.** An archive whose total uncompressed size exceeds 4 GiB, whose entries
  exceed 100 000, whose path exceeds 1 024 bytes, whose link target exceeds 4 096 bytes, or whose compression ratio exceeds 200 to 1
  [Default] is refused with `ORN_DLV_ARCHIVE_LIMIT` before more is read. The ratio of a zip
  entry is its declared uncompressed size against its compressed size, checked before the entry
  is read. The ratio of a gzip-compressed tar is that of the whole stream: the bytes decompressed
  so far against the compressed bytes read so far, checked while reading. A path or a link target
  over its limit is refused by its declared length, before its text is kept; one inside an extended header, when that header is read, and an extended header has
  at most 1 MiB. An image has at most 127 layers, and all of them together, a repeated one counted each time, keep the limits of size and of
  entries of one archive, compressed and decompressed. The digest of a repeated layer is computed once. The gzip members of all the layers together are at most 100 000, a repeated layer counted each time. An index, a manifest or a configuration has at most 4 MiB. What follows the end of a tar counts as its size. The check of an image uses at most 256 MiB of memory.
- **DLV-14.12.** **Signer.** A bundle is accepted only when its certificate has the issuer
  `https://token.actions.githubusercontent.com`, the subject
  `https://github.com/<owner>/<module>/<release_workflow>@refs/tags/v<version>`, the build
  trigger `push`, a GitHub-hosted runner, and the repository and owner numeric identifiers that
  CMP-6 records for the module.

## Codes

| Code | Meaning | Rule |
|---|---|---|
| `ORN_DLV_CONTRACT_UNKNOWN` | The sheet declares a C6 version this check does not know | DLV-14.3 |
| `ORN_DLV_SHEET_MISSING` | No release sheet among the files | DLV-5.1 |
| `ORN_DLV_SHEET_INVALID` | The sheet is not valid JSON, does not match the schema, or breaks a rule of DLV-5 that the schema cannot express | DLV-5 |
| `ORN_DLV_VERSION_MISMATCH` | Module or version differ between the sheet, the file names and the signature | DLV-5.3 |
| `ORN_DLV_MISSING_PLATFORM` | No archive for a required platform | DLV-2.1 |
| `ORN_DLV_ARCHIVE_LIMIT` | An archive exceeds a limit of DLV-14.11 | DLV-14.11 |
| `ORN_DLV_GLIBC_TOO_NEW` | A Linux program needs a glibc symbol newer than 2.34 | DLV-2.3 |
| `ORN_DLV_MISSING_IMAGE` | No image for a Linux platform where DLV-2.5 requires one | DLV-2.5 |
| `ORN_DLV_IMAGE_MISMATCH` | The program inside the image differs from the archive's, or the image can be read in more than one way or is not what its digests say (DLV-3.8) | DLV-2.5 |
| `ORN_DLV_FILE_NAME` | A file has a reserved ending but not a name of DLV-3 | DLV-3.2, DLV-3.4 |
| `ORN_DLV_FILE_MISSING` | A file listed in the sheet, or the checksums file, is absent | DLV-5.4, DLV-4.1 |
| `ORN_DLV_FILE_UNLISTED` | A file of DLV-3.2 or DLV-3.3 is not listed in the sheet | DLV-5.4 |
| `ORN_DLV_ARCHIVE_LAYOUT` | An archive has an enclosing directory, or lacks the license or notices | DLV-3.5 |
| `ORN_DLV_ARCHIVE_UNSAFE` | An archive entry has an absolute path, `..`, a link outside the archive, or another form than those accepted (DLV-3.9 to DLV-3.11) | DLV-3.5 |
| `ORN_DLV_PROGRAM_MISSING` | A program of the sheet is absent from an archive | DLV-5.5 |
| `ORN_DLV_CHECKSUMS_FORMAT` | The checksums file breaks the format | DLV-4.1 |
| `ORN_DLV_CHECKSUM_MISMATCH` | A file's SHA-256 differs from its checksums line or its sheet entry | DLV-4.1, DLV-5.4 |
| `ORN_DLV_SIGNATURE_MISSING` | A file has no `.sigstore.json` | DLV-4.2 |
| `ORN_DLV_SIGNATURE_INVALID` | A bundle does not verify, or its subject is not the file | DLV-4.2 |
| `ORN_DLV_SIGNER_UNEXPECTED` | A bundle verifies but its identity is not the one `ornis` holds for the module and tag | DLV-4.3 |
| `ORN_DLV_BOM_MISSING` | An archive has no bill of materials | DLV-4.5 |
| `ORN_DLV_BOM_INVALID` | A bill of materials breaks DLV-4.5 | DLV-4.5 |
| `ORN_DLV_CHECK_INCOMPLETE` | The check could not be completed | DLV-14.7 |

## Test cases

| # | Case | Expected result | Rule |
|---|---|---|---|
| 1 | A fixture release that meets C6 1.1 | Exit 0; empty findings | DLV-14.7 |
| 2 | A sheet declaring `delivery_contract` `9.0`; one of `1.0` | Exit 1; only `ORN_DLV_CONTRACT_UNKNOWN` | DLV-14.3 |
| 3 | The same fixture checked on two platforms | Byte-identical reports | DLV-14.6 |
| 4 | Two findings in two files | Sorted by file, then rule | DLV-14.5 |
| 4b | A sheet missing | `module`, `version` and `delivery_contract` are `null`; the file is the expected sheet name | DLV-14.5 |
| 4e | A sheet finding with the rule `DLV-9.6` | The line `failed DLV-5` | DLV-14.5 |
| 4f | A release without its checksums file | `ORN_DLV_FILE_MISSING` under `DLV-4.1`, naming `<module>-<version>-sha256sums.txt` | DLV-14.14 |
| 4g | Release files of `ceyx` `0.2.0` without a sheet | Only `ORN_DLV_SHEET_MISSING`, naming `ceyx-0.2.0-release.json` | DLV-14.14 |
| 4h | An archive named for `0.2.1` beside the sheet of `0.2.0` | `ORN_DLV_VERSION_MISMATCH` naming the archive; the archive is not checked further | DLV-14.14 |
| 4i | An unknown option | Exit 2; nothing on standard output; the three synopses on standard error | DLV-14.13 |
| 4j | `ornis-delivery --version` | Exit 0; standard output is `ornis-delivery <version>` and a line end | DLV-14.16 |
| 4k | A fixture release of `ornis` that meets C6 1.1, with the sheet of DLV-14.16 | Exit 0; empty findings | DLV-14.16 |
| 4l | `check --release ornis 0.1.0` with a stub of the GitHub API | The files are listed from the repository `ornis` | DLV-14.16, DLV-14.2 |
| 4d | An empty directory | One `ORN_DLV_SHEET_MISSING` whose file is `<module>-<version>-release.json` | DLV-14.5, DLV-5.1 |
| 4c | Two findings of one file with rules `DLV-14.3` and `DLV-5.4` | `DLV-14.3` first (byte order) | DLV-14.5 |
| 5 | An archive with a `../x` entry | Reported; no file is written outside the check's memory | DLV-14.4 |
| 6 | `check <directory>` with the network disabled | Same report as with the network | DLV-14.2 |
| 6b | `--release` when the download fails | Exit 2; `ORN_DLV_CHECK_INCOMPLETE` | DLV-14.7 |
| 7 | `--release` of a module with a file missing on the server | `ORN_DLV_FILE_MISSING` | DLV-14.2, DLV-5.4 |
| 7b | A fixture release with one bill of materials invalid | Standard output `ok DLV-2`, `ok DLV-3`, `failed DLV-4`, `ok DLV-5`, `ok DLV-14` | DLV-14.5 |
| 7c | A Linux program that is not an ELF file | Exit 2; `ORN_DLV_CHECK_INCOMPLETE` naming the archive | DLV-14.7, DLV-2.3 |
| 7d | A `.tar.gz` that is not gzip | Exit 2; `ORN_DLV_CHECK_INCOMPLETE` naming the archive | DLV-14.7 |
| 8 | A `service` release without a `linux-x86-64` image | `ORN_DLV_MISSING_IMAGE` | DLV-2.5 |
| 9 | An image whose program has another SHA-256 than the archive's | `ORN_DLV_IMAGE_MISMATCH` | DLV-2.5 |
| 10 | An archive of 100 001 entries | `ORN_DLV_ARCHIVE_LIMIT`; reading stops at the limit | DLV-14.11 |
| 10b | A tar entry that declares a long name of 3 GiB, and one a link target of 3 GiB | `ORN_DLV_ARCHIVE_LIMIT`; the memory used stays below 64 MiB | DLV-14.11 |
| 10c | An image of 128 layers; one of three layers of 40 000 entries; one that repeats a layer of 2 GiB three times; an extended header of 1 MiB and one byte; a manifest of 4 MiB and one byte; a layer of 200 MiB of empty gzip members repeated 127 times; an image with 100 001 gzip members; a layer with 5 GiB of zeros after its end | `ORN_DLV_ARCHIVE_LIMIT` each time | DLV-14.11 |
| 10d | An image at the limits of layers and of entries, each path of 1 024 bytes with as many folders as fit, and links among them | Read in less than 60 seconds and 256 MiB on the reference machine | DLV-14.11 |
| 11 | A zip entry, or the stream of a `.tar.gz`, whose compression ratio exceeds 200 to 1 | `ORN_DLV_ARCHIVE_LIMIT`; reading stops at the limit | DLV-14.11 |
| 12 | A Linux program that needs the symbol version `GLIBC_2.35` | `ORN_DLV_GLIBC_TOO_NEW` | DLV-2.3 |
| 13 | A bundle signed from a branch instead of the tag, or from a repository with another numeric identifier | `ORN_DLV_SIGNER_UNEXPECTED` | DLV-14.12 |
| 14 | A bundle whose certificate has expired at the time of the check but was valid at its time in the transparency log | Accepted; no finding | DLV-14.10 |
| 14b | A bundle whose checkpoint or signed entry timestamp has an invalid signature | `ORN_DLV_SIGNATURE_INVALID` | DLV-14.2, TEC-5.2 |
| 14c | An `ornis-sigstore` whose SHA-256 is not the one built with `ornis-delivery` | Exit 2; `ORN_DLV_CHECK_INCOMPLETE`; no bundle is verified | TEC-5.4 |
| 14d | TUF metadata whose `timestamp.json` expired after the build of the program but before the check | Verified; no finding | DLV-14.10 |
| 14e | TUF metadata whose `timestamp.json` had already expired at the build time of the program | Exit 2; `ORN_DLV_CHECK_INCOMPLETE` | DLV-14.10 |
| 14f | A bundle of Rekor v2 with an RFC 3161 time stamp inside the certificate's validity, and no signed entry timestamp | Verified; no finding | DLV-14.10 |
| 14g | A bundle whose RFC 3161 time stamp is outside the certificate's validity | `ORN_DLV_SIGNATURE_INVALID` | DLV-14.10 |
