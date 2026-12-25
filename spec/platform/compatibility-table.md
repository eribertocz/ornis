# Platform compatibility table

## Purpose

The compatibility table says which combination of module versions works together as Ornis,
tested by `ornis` with the real published releases on every required platform. It is built only
from what each module published (PRI-1): it reads each module's release sheet and runs each
module's programs, and never rebuilds anything. It does not replace the compatibility statement
each module publishes about its own dependencies (for example the compatibility matrix of
Accipiter); it adds the one thing no module can state alone: that the whole works together.

## Depends on

[`../delivery/contract.md`](../delivery/contract.md),
[`../delivery/release-sheet.md`](../delivery/release-sheet.md),
[`../delivery/runtime.md`](../delivery/runtime.md),
[`../delivery/check.md`](../delivery/check.md).

## CMP-1 Rows and Ornis versions

- **CMP-1.1.** A row of the table is one **platform set**: exactly one admitted release (CMP-3)
  of each module it includes, one release of the bundled provider (none before the practical test
  passes, IDP-5), and the C6 version under which they were admitted.
- **CMP-1.2.** Every row is one release of `ornis`, and the version of `ornis` identifies the
  row. The installer of that release installs exactly that set.
- **CMP-1.3.** A row that the installer offers MUST include Mergus, the Menura program, without which Mergus does not publish
  data for Accipiter, Accipiter and Ceyx. It includes Nucifraga when it has an admitted release that fits the row
  (CMP-2). A row states which modules it does not include. A row without one of the four is
  `ORN_CMP_ROW_INCOMPLETE`. [Default]
- **CMP-1.5.** **A row names files, not only versions.** From 0.3.0, for each module it holds the SHA-256 of its release sheet, `sheets`, whose `files` holds that of every file of the release (DLV-5.4). The
  updater compares it with the sheet that it was given, before it reads anything else of that module, and another one is refused as a file that is not verified (INS-1.3), whoever signed it: a tag
  that was moved and signed again after the admission would give files that nobody tested.
- **CMP-1.4.** The version of `ornis` follows the change from the previous row [Default]:

| What changed from the previous row | Version of `ornis` |
|---|---|
| Only patch releases of modules or of the bundled provider, or only `ornis` itself without a change visible to the customer | Patch |
| A minor release of a module, a module added, or a new feature of `ornis` | Minor |
| A major release of a module, a new major version of C6, or a change that needs the customer to act | Major |

  A change the table above does not name (a module removed, a module release older than the
  previous row's, a new minor version of C6, a change of the tested platforms, the bundled
  provider changed other than by a patch release) has no kind of its own: the check names it and
  the specification author decides with the maintainer.

## CMP-2 When releases fit together

- **CMP-2.1.** The releases of a row fit together when, for every release `A` in the row and
  every entry of `A.accepts`, the row's release of that module is inside `accepts[].versions`
  and, for every contract listed, the version that release `provides` is inside
  `accepts[].contracts[].versions`.
- **CMP-2.2.** An `accepts` entry for a module that the row does not include is not checked.
- **CMP-2.4.** Each `peer_places` entry of a release (DLV-6.8) names a place that the sheet of that module, in the
  same row, has in `state[]` with the role `durable`; otherwise `ORN_CMP_PLACE_ABSENT`. An entry for a module that the
  row does not include is not checked.
- **CMP-2.3.** A contract listed in `accepts[].contracts` that the other release does not list
  in `provides` makes the releases not fit (`ORN_CMP_CONTRACT_ABSENT`).

- **CMP-2.5.** **Checked each time.** CI checks CMP-1.3, CMP-1.5 and this section for every row that is not withdrawn, from the published sheets, on every change of the table and before a release of `ornis`; a finding stops both.
  The updater checks CMP-1.3 and this section again, from the sheets that it verified, before its first change, and refuses the row.

## CMP-3 Admission of a module release

A release is admitted when all of these pass, in this order. The first that fails stops the
admission and its code is recorded.

| Step | What `ornis` does | Fails with |
|---|---|---|
| 1 | Runs the delivery check on the published release (DLV-14.9) | The finding codes of DLV-14 |
| 2 | Installs the release alone on every required platform, from its archive | `ORN_CMP_INSTALL_FAILED` |
| 3 | Runs the cases of `delivery/runtime.md` on every required platform | `ORN_CMP_RUNTIME_FAILED`, naming the case and the platform |
| 4 | Upgrades from the release of the same module in the latest current row, runs its example, compares | `ORN_CMP_UPGRADE_FAILED` |

- **CMP-3.2.** **The bundled provider** is admitted when: the attestation that its authors published for the release (`signer`: their workflow at the tag of that version) is valid and names each SHA-256 of
  `bundled_provider.files`; its settings are those that IDP-4.7 knows; and the conformance suite of its door passes with those same files on every platform of the row. The pull request that writes the row
  records the attestation, with the numeric identifiers of its repository and of its owner. The runner of DLV-14.12 is not asked of it: that rule is for the modules of the platform.
- **CMP-3.1.** Admission is per release: once admitted, a release stays admitted for its C6
  version. A release is admitted again only under a new major version of C6.

## CMP-4 Testing a platform set

- **CMP-4.1.** Before a row becomes a release of `ornis`, on every platform and door of INS-1.7 that it offers: a fresh
  installation of the whole set; the first start (both identity paths: a company provider and the
  bundled provider); the cross-module conformance suite C2 (XMC, from 0.4.0); a backup and a
  restore of the whole installation, compared; and the upgrade from the latest current row and from each other row of `upgrades_from`.
- **CMP-4.2.** A row whose test fails on any of them is not published.
- **CMP-4.3.** The tests of CMP-3 and CMP-4 use only invented data and the published examples of
  the modules.
- **CMP-4.4.** **Two runs.** The files of `ornis` are signed only by the workflow of the tag, and the table inside them holds results of the tests. So the tests of
  CMP-4.1 run twice:
  1. the **candidate run**, on a commit of `main`, with files signed by a test identity that only a test build of the programs accepts, and that are never
     published. A pull request writes its results in the table, with that commit as `tested_commit`;
  2. the **run of the release**, on the tag, with the signed files (CIN-2.3). It fails when a case fails or a pause is longer than `pause_minutes`.

## CMP-5 Status of a row

| Status | Meaning |
|---|---|
| `current` | The latest published row of its major version |
| `superseded` | An earlier row that no longer receives fixes; it can still be installed with a warning |
| `withdrawn` | A row that MUST NOT be installed; the installer refuses it and names a row to move to |

- **CMP-5.1.** A row is `withdrawn` when one of its releases, or a component of their bills of
  materials, has a published advisory of high or critical severity and a later row fixes it.
- **CMP-5.2.** `ornis` compares the bills of materials of every `current` and `superseded` row
  with the published advisories of their components and of the modules (DLV-13) at least once a
  day, and opens an issue in this repository for each new match, titled `Advisory: <identifier> in <module> <version>`, where the module may be the bundled
  provider. A match is known when an issue of that exact title exists, open or closed.
- **CMP-5.3.** Only the `current` row receives fixes, within the days of UPG-4.1.

## CMP-6 Identities of the modules

The delivery check accepts only these signing identities (DLV-4.3). A change is a specification
change of this file, made after the module's specification author confirms it through the
maintainer.

Owner identifier of every repository: `63833131`. [Verified: GitHub, 2026-12-19]

| Module | Repository | Repository identifier | Release workflow |
|---|---|---|---|
| `ornis` | `https://github.com/eribertocz/ornis` | `1472578545` | `.github/workflows/release.yml` |
| `mergus` | `https://github.com/eribertocz/mergus` | `1464808678` | `.github/workflows/release.yml` [Verified: repository, 2026-12-19] |
| `menura` | `https://github.com/eribertocz/menura` | `1459400766` | `.github/workflows/release-distribution.yml` [Verified: repository and its `v1.6.1` release run, 2026-12-21] |
| `accipiter` | `https://github.com/eribertocz/accipiter` | `1472577652` | `.github/workflows/release.yml` [Verified: repository, 2026-12-19] |
| `ceyx` | `https://github.com/eribertocz/ceyx` | `1486249629` | `.github/workflows/release.yml` [Verified: repository, 2026-12-19] |
| `nucifraga` | `https://github.com/eribertocz/nucifraga` | `1486250199` | None yet: no release [To verify] |

The bundled provider is verified against its own upstream identity, recorded with each row
(IDP-4.3).

## CMP-7 Publication

- **CMP-7.1.** Every release of `ornis` attaches the whole table as `ornis-<version>-compatibility.json`
  and as a readable page `ornis-<version>-compatibility.md`, both generated from the same data.
  The page is the heading `# ornis-<version>-compatibility`, a blank line, and one Markdown table
  whose column headings are the field names of a row in the order of the schema, one line per
  row, newest first, with one final newline. It holds no other text, so it needs no catalog. The cell of `summary` is `es: <text> en: <text>`, that of
  `security_only` is `true` or `false`, that of `downgrade` is `ornis <value>, bundled_provider <value>`, and one of a field that a row does not have is empty.
- **CMP-7.2.** The table lists every row ever published, newest first, with its status at the
  time of that release.
- **CMP-7.3.** From `ornis` 0.4.0, each new row also has `summary`, `pause_minutes`, `security_only`,
  `upgrades_from` and `downgrade`: an installed version cannot hold the texts of a later one. `security_only` is `true` only when nothing but patch
  versions change and at least one of them lists an advisory (DLV-13.3). The writer refuses such a row without one of the five.
- **CMP-7.4.** The schema is for the writer. A reader ignores a field that it does not know, so that an old
  installation reads a later table. A change that an old reader cannot follow, such as a new module or a new platform, raises `table`; the release then attaches the previous form too, while
  a path of UPG-1.16 needs it.

## Fields

The table is one JSON object, valid against
[`../contracts/schemas/compatibility-table-1.schema.json`](../contracts/schemas/compatibility-table-1.schema.json),
with `table` set to `1` and the list `rows`. The examples are in
[`../contracts/examples/compatibility-table-1/`](../contracts/examples/compatibility-table-1/): `table-from-0-4-0.json` has the fields of
CMP-7.3; `table.json` was written before them and shows only the form.

| Field | Type | Meaning |
|---|---|---|
| `rows[]` | list | Newest first |
| `rows[].ornis` | version | The `ornis` release of the row |
| `rows[].status` | `current`, `superseded`, `withdrawn` | CMP-5 |
| `rows[].delivery_contract` | `MAJOR.MINOR` | The C6 version of admission |
| `rows[].platforms` | list of platform identifiers | The platforms where CMP-4 passed with every door that INS-1.7 gives them |
| `rows[].modules` | object, module name → version | The releases of the row |
| `rows[].sheets` | object, module name → SHA-256 | The release sheet of each module of `modules`, with the same names (CMP-1.5); from 0.3.0 |
| `rows[].not_included` | list of module names | CMP-1.3 |
| `rows[].bundled_provider` | `{name, version, signer, files}` or `null` | The bundled provider of the row, `null` before IDP-5 passes. `files` is a list of `{platform, name, sha256}`, one for each platform of the row; a row with a provider and without them is not installed (IDP-4.3) |
| `rows[].configuration_names` | object, module name → file name; optional | The name of the configuration file of a module that finds it by its name, as `project.toml` of Mergus (PRC-5.9); one that is absent uses `<module>.toml` |
| `rows[].kept_folders` | object, module name → list of folder names; optional | What a tool keeps for itself inside its project, which a new project never replaces (FIG-3.4) |
| `rows[].clients` | object, module name → `{redirect_paths, sign_out_paths, back_channel_logout_path, offline_access, scopes}` | The addresses of the client of each module that signs persons in (IDP-7.10), and the scopes that it asks for (ACS-1.11); the writer refuses a client without `scopes`, and a reader gives it none; from 0.3.0 |
| `rows[].tested_commit` | 40 hexadecimal digits | The commit of `ornis` that ran CMP-4 |
| `rows[].summary` | `{es, en}`, plain text, at most 600 characters each | What the row brings, for UPG-1.2 |
| `rows[].pause_minutes` | integer | Twice the longest pause of the candidate run (CMP-4.4), rounded up, so that a slower computer does not pass it [Default] |
| `rows[].security_only` | boolean | UPG-3.1 |
| `rows[].upgrades_from` | list of versions | The rows from which CMP-4 proved the upgrade |
| `rows[].downgrade` | `{ornis, bundled_provider}`, each `supported` or `restore_only` | UPG-1.15 |
| `rows[].withdrawn_for` | list of advisory identifiers | Only when `withdrawn` |
| `rows[].move_to` | version or `null` | Only when `withdrawn`: the row to move to |

## Codes

| Code | Meaning | Rule |
|---|---|---|
| `ORN_CMP_NOT_FITTING` | A release is outside another's accepted range | CMP-2.1 |
| `ORN_CMP_CONTRACT_ABSENT` | An accepted contract is not provided | CMP-2.3 |
| `ORN_CMP_PLACE_ABSENT` | A place read by another module is not in the sheet of its owner | CMP-2.4 |
| `ORN_CMP_ROW_INCOMPLETE` | A row lacks Mergus, Menura, Accipiter or Ceyx | CMP-1.3 |
| `ORN_CMP_INSTALL_FAILED` | The release does not install from its archive | CMP-3 |
| `ORN_CMP_RUNTIME_FAILED` | A case of `delivery/runtime.md` fails | CMP-3 |
| `ORN_CMP_UPGRADE_FAILED` | The upgrade from the current row loses or changes something | CMP-3 |

## Test cases

| # | Case | Expected result | Rule |
|---|---|---|---|
| 1 | Ceyx accepts Accipiter `">=0.5.0, <0.6.0"`; the row has Accipiter `0.6.0` | `ORN_CMP_NOT_FITTING` | CMP-2.1 |
| 2 | Accipiter accepts a Mergus contract `manifest` the Mergus release does not provide | `ORN_CMP_CONTRACT_ABSENT` | CMP-2.3 |
| 2b | Accipiter reads a place `published` that the Mergus release does not list | `ORN_CMP_PLACE_ABSENT` | CMP-2.4 |
| 3 | Ceyx accepts a Nucifraga range; the row does not include Nucifraga | Fits | CMP-2.2 |
| 4 | A row without Accipiter, and one without Menura | `ORN_CMP_ROW_INCOMPLETE` | CMP-1.3 |
| 5 | A row that changes only Ceyx `0.2.0` to `0.2.1` | `ornis` patch version | CMP-1.4 |
| 6 | A release that fails the runtime case 4 on `windows-x86-64` only | Not admitted; the code names the case and the platform | CMP-3 |
| 7 | A high-severity advisory on a component of a `superseded` row, fixed in a later row | The row becomes `withdrawn` with `move_to` | CMP-5.1 |
| 8 | The same table data | Byte-identical `.json` and `.md` | CMP-7.1 |
| 9 | A row of 0.3.0 with every platform of INS-1.7 passed and none of macOS; one with a platform failed | Published, without macOS in `platforms`; not published | CMP-4.1, CMP-4.2 |
| 10 | A release whose programs accept the test identity; the run of the release with a pause longer than `pause_minutes` | Never published; nothing attached | CMP-4.4 |
| 11 | The same advisory found on two days, its issue closed between both | One issue | CMP-5.2 |
| 12 | A table with a field, in the table and in a row, that the reader does not know | Read; the writer refuses it | CMP-7.4 |
| 13 | A row of 0.4.0 without `pause_minutes` | Refused by the writer | CMP-7.3 |
| 14 | A release of the right version, signed by the right workflow, whose sheet is not the one of the row | Refused by the updater, naming the sheet; nothing installed | CMP-1.5 |
| 15 | A row of 0.3.0 without `sheets`, with one missing and with one of a module that it does not include | Refused by the writer and by the updater | CMP-1.5 |
| 16 | A row whose releases do not fit, or without Ceyx, in a table with a good signature | CI fails; the updater refuses it before any change | CMP-2.5 |
