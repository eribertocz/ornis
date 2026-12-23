# Verify a release of `ornis`

Every release of `ornis` can be checked without the network, in two ways: with the program
`ornis-delivery`, which verifies every file and its signature, and with the SHA-256 sum of a
file, which needs only a tool of your system (CIN-2.5).

## The files of a release

A release `<version>` attaches, among others:

| File | What it is |
|---|---|
| `ornis-<version>-<platform>.tar.gz`, or `.zip` for Windows | The archive of one platform: `ornis-delivery`, `ornis-sigstore`, in every 0.2.y `ornis-practical-test` (the program of the practical test, PRT-2.1), the directory `trust/`, `LICENSE` and `NOTICES` |
| `ornis-<version>-<platform>.cdx.json` | The bill of materials of that archive |
| `ornis-<version>-release.json` | The release sheet: every archive and bill of materials, with its SHA-256 |
| `ornis-<version>-sha256sums.txt` | The SHA-256 sum of every file above, and of the other attached files |
| `<file>.sigstore.json` | The signature and provenance of `<file>`, made by the release workflow of `ornis` for the tag `v<version>` |

The platforms are `linux-x86-64`, `linux-arm64`, `macos-x86-64`, `macos-arm64` and
`windows-x86-64`.

## With `ornis-delivery`

`ornis-delivery` checks the release files of a directory against the delivery contract C6: every
file name, every SHA-256 sum, the release sheet, every bill of materials, every archive, and every
signature, which must be made by the release workflow of the repository `eribertocz/ornis` for
the tag of the release. It verifies the signatures with the proof of inclusion inside each
bundle and with the Sigstore trust material in the directory `trust/` next to the program, so it
reads nothing from the network.

1. Copy every file of the release into one directory, for example `release/`: the archives, the
   bills of materials, the release sheet, the checksums file and every `.sigstore.json` file.
2. Unpack the archive of your platform into another directory, for example `program/`, so that
   `ornis-delivery`, `ornis-sigstore` and `trust/` stay together:

   ```sh
   mkdir program
   tar -xzf release/ornis-<version>-linux-x86-64.tar.gz -C program
   ```

   On Windows, unpack `ornis-<version>-windows-x86-64.zip` with the file explorer or with
   `Expand-Archive` in PowerShell.
3. Run the check:

   ```sh
   program/ornis-delivery check release --report report.json
   ```

   It prints one line per rule group, `ok` or `failed`, and writes the findings to
   `report.json`. The exit code is `0` when the release meets C6 and every signature verifies,
   `1` when there is at least one finding, and `2` when the check could not be completed.
   It knows the versions `1.0` and `1.1` of C6; a release sheet that declares another version is
   the finding `ORN_DLV_CONTRACT_UNKNOWN`, and nothing else is checked.

The check accepts an archive only in the form that the usual tools write and read alike, and reads
every file in it to its end: an archive with two files of one name, a name that a system cannot
write, bytes that nothing lists or a wrong checksum is the finding `ORN_DLV_ARCHIVE_UNSAFE`
(DLV-3.9 to DLV-3.11). An image holds one image only (DLV-3.8). The check does not look for a file made
on purpose to be also valid in a format that it does not read: the signature of the module answers
for that (DLV-3.12).

The program you run verifies the files, so start from a copy of `ornis-delivery` you already
trust when you can: the `ornis-delivery` of an earlier release checks a newer release in the
same way. `program/ornis-delivery --version` prints the version of the program you run.

## With the SHA-256 sum

The checksums file holds one line per file: its SHA-256 sum, two spaces and its name. Compute
the sum of the file you downloaded and compare it with its line.

- Linux: `sha256sum --check --ignore-missing ornis-<version>-sha256sums.txt`, in the directory
  of the files; it prints `OK` for each file present.
- macOS: `shasum -a 256 --check --ignore-missing ornis-<version>-sha256sums.txt`.
- Windows, in PowerShell: `(Get-FileHash ornis-<version>-windows-x86-64.zip -Algorithm SHA256).Hash.ToLower()`,
  then compare the result with the line of that file.

A matching sum proves that the file is the one the checksums file lists. The checksums file is
itself proved only by its signature `ornis-<version>-sha256sums.txt.sigstore.json`, which
`ornis-delivery` verifies: check it once with `ornis-delivery`, then the sums are enough for every
other file.
