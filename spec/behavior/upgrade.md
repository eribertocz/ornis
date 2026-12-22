# Upgrades and security fixes

## Purpose

An upgrade moves the whole installation, `ornis` included, to a later row of the compatibility
table, never a single piece. This file states how a row is found, verified, applied and undone,
and the commitment for security fixes.

## Depends on

[`../platform/compatibility-table.md`](../platform/compatibility-table.md) (CMP),
[`../delivery/runtime.md`](../delivery/runtime.md) (DLV-11), [`backup.md`](backup.md) (BKP),
[`processes.md`](processes.md) (PRC-5, PRC-7), [`notices.md`](notices.md) (NTC).

## UPG-1 How an upgrade runs

- **UPG-1.1.** Upgrading means passing to a later row. `ornis` never upgrades one module alone and
  never offers an earlier row.
- **UPG-1.2.** The notice states in plain words what the row brings, whether there is a pause and
  how many minutes.
- **UPG-1.3.** `ornis` downloads the files of the row into the staging folder, verifies each
  (INS-1.3), and hands the row to the updater (PRC-5.2), which verifies again. If a file fails,
  nothing is applied and the console says why (`ORN_UPG_UNVERIFIED`). Before downloading it checks
  the free space (`ORN_UPG_SPACE`).
- **UPG-1.4.** One button, a quiet hour, a notice to every person before the pause.
- **UPG-1.5.** A backup first; if a step fails, the whole set returns to the previous row by
  itself (EXP-3.3), through DLV-11.3 or the backup.
- **UPG-1.6.** Several rows behind: one button; `ornis` passes through every intermediate row that
  DLV-11.1 requires and verifies each step. Offline installations load the row as a file.
- **UPG-1.7.** **Upgrading `ornis` itself.** The updater installs the new `ornis` beside the old one
  and starts it. The new `ornis` MUST answer its own probe within 60 seconds; otherwise the updater
  starts the old one again and the upgrade is undone.
- **UPG-1.8.** A withdrawn row (CMP-5.1) is used only as an intermediate step of UPG-1.6 or as the
  target of a restore immediately followed by an upgrade (BKP-5.3), with no service open to
  persons in between.

- **UPG-1.9.** **Returning later** (ADM-5.2). When every module of the row declares `supported`
  (DLV-11.3), returning changes only the programs. Otherwise it is a restore of the backup made
  before the upgrade: the screen states first the instant it goes back to and that everything after
  it is lost, and BKP-5.2 and BKP-5.6 apply. Without that backup the action is not offered. The
  backup made before an upgrade is kept until the next upgrade, outside the counts of BKP-1.1.

## UPG-2 Finding a new row

- **UPG-2.1.** Once a day, at a random minute of the quiet hour, `ornis` reads the compatibility
  table attached to the latest release of `ornis` and its signature, verifies it (DLV-14.10,
  CMP-6), and sends nothing about the installation; the request carries a fixed generic user
  agent with no version (EXP-6.2).
- **UPG-2.2.** `ornis` keeps the highest table version it has verified and refuses a lower one.
  The highest is that whose newest row names the latest `ornis`. When no check has succeeded for 14
  days [Default], a lasting notice says so. The first start makes the first check when the computer
  is online and says when a later row exists. An offline installation learns of a
  withdrawal only when a new file is loaded; SEC-4 states it.
- **UPG-2.3.** When the current row is withdrawn, a severe notice says so with the row that fixes
  it.

## UPG-3 Night-time security rows

- **UPG-3.1.** The first start offers, recommends and selects applying security rows by themselves
  at the quiet hour. A row is a security row when its notes list an advisory (DLV-13.3) and nothing
  else changes for persons. The next morning a notice says what was applied.

## UPG-4 Commitment

- **UPG-4.1.** `ornis` publishes the row with the fix within 7 days of a severe fault and within 30
  days of any other, counted from the release of the fixed module, or from the disclosure for the
  bundled provider [Maintainer, decision 1]. The commitment binds `ornis`, not the customer.
- **UPG-4.2.** Only the `current` row receives fixes (RDM-4.7). A withdrawal is published as a new
  patch release within the same days.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_UPG_UNVERIFIED` | UPG-1.3 | A file of the row failed verification |
| `ORN_UPG_SPACE` | UPG-1.3 | Not enough room to stage the row |
| `ORN_UPG_TABLE_OLDER` | UPG-2.2 | The table is older than the one already verified |
| `ORN_UPG_ORNIS_FAILED` | UPG-1.7 | The new `ornis` did not answer; undone |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | One file of the next row with a wrong signature | Nothing applied; cause stated | UPG-1.3 |
| 2 | Step 3 fails | Previous row back | UPG-1.5 |
| 3 | Three rows behind, one withdrawn in between | Applied in order; no service open on the withdrawn row | UPG-1.6, UPG-1.8 |
| 4 | New `ornis` that never answers | Old `ornis` back within 60 s | UPG-1.7 |
| 5 | Capture of the daily check | One request; no version in it | UPG-2.1 |
| 6 | A replayed older table | `ORN_UPG_TABLE_OLDER` | UPG-2.2 |
| 7 | Security row at night, nobody present | Applied; notice next morning | UPG-3.1 |
| 8 | Fifteen days without a successful check | Lasting notice | UPG-2.2 |
| 9 | Return three weeks after an upgrade with a module `restore_only` | The instant and the loss are stated; restored from the backup made before | UPG-1.9 |
