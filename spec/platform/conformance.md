# Cross-module conformance C2

## Purpose

The suite that proves that the modules of one row work as one product: the same question gives the
same answer and the same refusal through every channel, and nothing is lost or shown unproved. A row
that fails it is not published (CMP-4.2).

## Depends on

[`compatibility-table.md`](compatibility-table.md) (CMP-4), [`../delivery/runtime.md`](../delivery/runtime.md) (DLV-6 to DLV-12),
[`../behavior/access.md`](../behavior/access.md) (ACS), [`../behavior/upgrade.md`](../behavior/upgrade.md) (UPG),
[`../behavior/backup.md`](../behavior/backup.md) (BKP), [`../engineering/testing.md`](../engineering/testing.md) (TST-3, TST-5).

## XMC-1 How it runs

- **XMC-1.1.** C2 runs on every candidate row, on every platform and door of INS-1.7 that the row lists,
  with the published files of the modules and the files of `ornis` of CMP-4.4, installed by the real installer.
- **XMC-1.2.** Its data are the published examples of the modules, at the versions of the row. `ornis` writes no manifest,
  no model and no dashboard. The expected figures are those that the examples state; without a stated figure, a case is
  `ORN_CMP_CONFORMANCE_INCOMPLETE`, never a figure copied from a first run.
- **XMC-1.3.** The company path uses an OpenID Connect provider that the test starts, with keys made in that run. No case needs a secret of the
  repository nor a host outside the test machine, once the files of the row are there.
- **XMC-1.4.** Each case acts only through what a person or a published contract offers: a browser, an address, a
  command of the release sheet. It never reads the private state of a module.
- **XMC-1.5.** A failed case is `ORN_CMP_CONFORMANCE_FAILED`, naming the case, the door and the platform. No case is retried
  (TST-1.3) and every case runs after a failure, so that one run shows them all.
- **XMC-1.6.** The result of a run is one file per platform and door, `ornis-<version>-conformance-<door>-<platform>.json`, attached to
  the release (RDM-3). It holds no token, no secret and no key. It is valid against
  [`conformance-1.schema.json`](../contracts/schemas/conformance-1.schema.json), with an [example](../contracts/examples/conformance-1/containers.json), and
  has every case of C2, in the order of the table below. One that did not run is `failed`.
- **XMC-1.7.** The cases of the server door run in containers directly on the Linux runner; those of the office door, in the machines of TST-5.1.
  GitHub does not support nested virtualization officially [Verified: GitHub documentation, 2026-12-23]: if it stops working, the row
  waits, and the check is never reduced.

## XMC-2 What it proves

- **XMC-2.1.** **One figure, everywhere.** For the same person and the same question, every channel of the row and every platform
  gives the same canonical result, with a receipt that verifies.
- **XMC-2.2.** **One refusal, everywhere.** What a person may not see is refused by every channel, and no answer, error or time
  stamp tells that it exists, beyond what the contract of the module states.
- **XMC-2.3.** **Nothing unproved is shown.** With a receipt missing, altered or of another question, no channel shows the figure.
- **XMC-2.4.** **Access ends in time.** A person removed, lowered or deactivated loses access in every service within the bound of ACS-4.
- **XMC-2.5.** **Time does not break it.** After an upgrade, its undo, a later return, a restore and a move between doors, the same questions
  have the same answers, the audit chain is whole, and a receipt signed before still verifies.

## Fields and codes

| Field | Type | Meaning |
|---|---|---|
| `conformance` | integer, `1` | The version of this format |
| `ornis`, `commit` | version; 40 hexadecimal digits | The row and the commit that ran |
| `door`, `platform` | `system` or `containers`; platform identifier | Where it ran |
| `engine` | `{name, version, rootless}` or `null` | The container engine, only with the door `containers` |
| `files[]` | list of `{name, sha256}` | The packages of the row that were installed (INS-1.10) |
| `cases[].case` | text | The number of the case |
| `cases[].outcome` | `passed`, `failed`, `incomplete` | `incomplete` is `ORN_CMP_CONFORMANCE_INCOMPLETE` |
| `cases[].code` | code or `null` | `null` only when it passed |
| `cases[].milliseconds` | integer | How long it took |

| Code | Rule | Meaning |
|---|---|---|
| `ORN_CMP_CONFORMANCE_FAILED` | XMC-1.5 | A case of C2 failed |
| `ORN_CMP_CONFORMANCE_INCOMPLETE` | XMC-1.2 | A published example does not state what a case needs |

## Test cases

Cases 1 to 13 are those of C2; the case 14 tests C2 itself. "Channel" is each way in the row to ask for a figure: Ceyx, the published
interface of Accipiter and, when the row includes it, Nucifraga.

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Mergus publishes its example, Accipiter reads it, a dashboard of the example of Ceyx is opened | The figure stated, with its receipt verified | XMC-2.1 |
| 2 | Case 1 through every channel and on every platform and door | The same canonical result | XMC-2.1 |
| 3 | The same question by two persons with different scopes, and by one without any | Each its own rows; a refusal, the same in every channel | XMC-2.2 |
| 4 | A token of another issuer, for another audience, expired, and with an altered signature, at every service | Refused by each | XMC-2.2 |
| 5 | A receipt altered on its way, one missing, and one of another question, by a test program between both services, in the path of a company certificate whose authority is that of the test | The figure is not shown | XMC-2.3 |
| 6 | Accipiter stopped, then started | An error and never a figure; it works again with no action | XMC-2.3 |
| 7 | A person deactivated, one lowered and one removed, with open sessions, on both identity paths | No access within the bound of ACS-4 | XMC-2.4 |
| 8 | A leaf certificate renewed while questions are asked | No question fails | XMC-2.5 |
| 9 | The upgrade of UPG-1.10, its undo at step 6, and a later return | Same answers, whole chain | XMC-2.5 |
| 10 | A receipt signed before the upgrade, verified after it | It verifies | XMC-2.5 |
| 11 | Backup in the office door and restore in the server door, and the reverse, with a company certificate and the same address | Same answers, whole chain | XMC-2.5 |
| 12 | The same path in Spanish and in English | Every screen and error in that language | XMC-2.1 |
| 13 | The expected figure of case 1 changed on purpose | `ORN_CMP_CONFORMANCE_FAILED`; the row is not published | XMC-1.5 |
| 14 | The result of a run in which one case did not run | Valid against the schema, with every case, and that one `failed` | XMC-1.6 |
