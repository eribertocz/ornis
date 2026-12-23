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
- **UPG-1.4.** One button, a quiet hour, a notice to every person before the pause. Until Ceyx shows notices
  (OPEN-4), persons are told by the page of NET-4.4 and, where a mail server is configured, by mail at least 30 minutes
  before a pause outside the quiet hour [Default]. Without mail, the console tells the administrator that nobody is warned.
- **UPG-1.5.** A backup first; if a step fails, the whole set returns to the previous row by
  itself (EXP-3.3), in the order and up to the point of UPG-1.10 and UPG-1.11.
- **UPG-1.6.** Several rows behind: one button; `ornis` passes through every intermediate row that
  the path of UPG-1.16 names and verifies each step. Offline installations load the row as a file.
- **UPG-1.7.** **Upgrading `ornis` itself.** The updater installs the new `ornis` beside the old one,
  and starts it once the old one has ended and freed its lock (PRC-7.6). The new `ornis` MUST answer its own probe within 60 seconds; otherwise the updater
  starts the old one again, which answers within 60 more, and the upgrade is undone (`ORN_UPG_ORNIS_FAILED`). Until the commit of
  UPG-1.11, the new `ornis` writes in the state folder only files that the old one reads.
- **UPG-1.8.** A withdrawn row (CMP-5.1) is used only as an intermediate step of UPG-1.6 or as the
  target of a restore immediately followed by an upgrade (BKP-5.3), with no service open to
  persons in between. The one exception is UPG-1.13.
- **UPG-1.9.** **Returning later** (ADM-5.2). When every row passed since the one to return to declares `supported`
  for every module (DLV-11.3), for `ornis` and for the bundled provider (UPG-1.15), returning changes only the programs. Otherwise it is a restore of the backup made
  before the upgrade: the screen states first the instant it goes back to and that everything after
  it is lost, and BKP-5.2 and BKP-5.6 apply. Without that backup the action is not offered. The
  backup made before an upgrade is kept until the next upgrade, outside the counts of BKP-1.1.
- **UPG-1.10.** **Order of an upgrade.**
  1. The lock, the path (UPG-1.16), the room (UPG-1.17), and every file staged and verified.
  2. The pause: Ceyx, Nucifraga, Accipiter and the bundled provider stop and are held (PRC-7.3).
  3. The backup, verified (BKP-1.6). BKP-1.4 does not apply: no module works for persons while it is made, so nothing written
     is missing from it. A module whose backup command needs its service running is started for `ornis` only.
  4. The updater and the helpers, then `ornis`.
  5. For each module, in the order of PRC-2.4: the program, the configuration changes (DLV-11.4) and the migration (DLV-11.2).
  6. Each service starts reachable from the computer only, and answers its probe.
  7. The commit: one durable entry in the journal of the updater.
  8. The services open to persons.
- **UPG-1.11.** **One point of no return.** Before the commit, any failure or power cut undoes the whole upgrade,
  the state first and the programs last, with `ORN_UPG_FAILED` naming the step and the module. After it, nothing is undone by
  itself, because a person may have worked: a service that fails has the actions of ADM-5.2. The entry of the updater alone
  decides which of both applies; the journal of `ornis` follows it.
- **UPG-1.12.** The previous row of an upgrade is the row in service when it began, never an intermediate one.
  The updater records it before step 4, and one backup serves for the whole upgrade.
- **UPG-1.13.** An automatic undo MAY return to a withdrawn row and open its services, with the severe
  notice of UPG-2.3: an installation that worked is not closed because its fix failed. Returning later to a withdrawn row states
  the advisory and is confirmed (ACS-3.5).
- **UPG-1.14.** **The updater changes itself** by replacing one stable link in one durable step, and keeps
  its previous version until the commit. A start step of the system, which no upgrade replaces before its commit, returns the
  previous updater when the new one has not confirmed its start. Until the commit, the updater accepts the local calls of
  `ornis` of both rows.
- **UPG-1.15.** The table states, for each row, `downgrade` for `ornis` and for the bundled provider
  (CMP-7.3). A value that CMP-4 did not prove is `restore_only`.
- **UPG-1.16.** **Path.** The shortest one through `upgrades_from` (CMP-7.3); between equals, the one with the later
  rows. Without a path, `ORN_UPG_NO_PATH`. A file loaded by a person is verified complete before
  anything else. When the path needs other rows, `ORN_UPG_ROWS_MISSING` names each file, and nothing changes until all are loaded.
- **UPG-1.17.** **Room and way back.** Before the pause, `ornis` checks the room for the files, the programs, the
  backup and twice the durable state [Default] (`ORN_UPG_SPACE`), and that the backup folder answers (`ORN_BKP_FOLDER_ABSENT`). Until the
  commit, the state from before stays on the disk of the installation, and an undo uses it without the backup folder. The
  verified files of the previous row are kept until the next upgrade.
- **UPG-1.18.** BKP-5.6 does not apply to an undo before the commit: nobody could change an access since the pause,
  so the sessions stay valid.

## UPG-2 Finding a new row

- **UPG-2.1.** Once a day, at a random minute of the quiet hour, `ornis` reads the compatibility
  table attached to the latest release of `ornis` (UPG-2.4) and its signature, verifies it (DLV-14.10,
  CMP-6), and sends nothing about the installation; the request carries a fixed generic user
  agent with no version (EXP-6.2).
- **UPG-2.2.** `ornis` keeps the highest table version it has verified and refuses a lower one.
  The highest is that whose newest row names the latest `ornis`. When no check has succeeded for 14
  days [Default], a lasting notice says so. The first start makes the first check when the computer
  is online and says when a later row exists. An offline installation learns of a
  withdrawal only when a new file is loaded; SEC-4 states it.
- **UPG-2.3.** When the current row is withdrawn, a severe notice says so with the row that fixes
  it.
- **UPG-2.4.** The latest release is the one with the highest version among the published releases of
  `ornis`, pre-releases included, read from their list: what GitHub calls "latest" leaves out every
  pre-release [Verified: GitHub documentation and this repository, 2026-12-23]. Its table is accepted only with the signer of CMP-6 for the tag of that
  version, and only when its newest row is that version (`ORN_UPG_UNVERIFIED`).
- **UPG-2.5.** **Changes of the signing root.** Every release of `ornis` and every upgrade file carry the whole
  chain of root metadata of Sigstore, from the first root that any published `ornis` embeds to the current one. Before it verifies a
  row, the updater walks the chain from its own root, each version signed by the threshold of the one before and by its own, as the
  specification of TUF states, and uses the `trusted_root.json` it reaches. It refuses a lower version than one it already used. So an old
  installation can always verify the row that brings its fixes.

## UPG-3 Night-time security rows

- **UPG-3.1.** The first start offers, recommends and selects applying security rows by themselves
  at the quiet hour. A row is a security row only when its `security_only` is `true` (CMP-7.3). The next morning a notice says what was applied.
- **UPG-3.2.** At the quiet hour the order is: the check, the security row, the backup of the day. The backup of an
  upgrade that ended well counts as that of the day. A task that finds the lock taken waits at most 60 minutes [Default];
  then it counts as missed. A row that failed at night is not tried again by itself: a severe notice asks for a person.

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
| `ORN_UPG_SPACE` | UPG-1.3, UPG-1.17 | Not enough room for the upgrade |
| `ORN_UPG_TABLE_OLDER` | UPG-2.2 | The table is older than the one already verified |
| `ORN_UPG_FAILED` | UPG-1.11 | A step failed; the upgrade was undone |
| `ORN_UPG_NO_PATH` | UPG-1.16 | No tested path leads to the row |
| `ORN_UPG_ROWS_MISSING` | UPG-1.16 | The path needs rows that are not loaded |
| `ORN_UPG_ORNIS_FAILED` | UPG-1.7 | The new `ornis` did not answer; undone |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | One file of the next row with a wrong signature | Nothing applied; cause stated | UPG-1.3 |
| 2 | Step 3 fails | Previous row back | UPG-1.5 |
| 3 | Three rows behind, one withdrawn in between | Applied in order; no service open on the withdrawn row | UPG-1.6, UPG-1.8 |
| 4 | New `ornis` that never answers; new updater that never answers; power cut while either is replaced | The old ones back; `ornis` within 120 s | UPG-1.7, UPG-1.14 |
| 5 | Capture of the daily check | One request; no version in it | UPG-2.1 |
| 6 | A replayed older table | `ORN_UPG_TABLE_OLDER` | UPG-2.2 |
| 7 | Security row at night, nobody present | Applied; notice next morning | UPG-3.1 |
| 8 | Fifteen days without a successful check | Lasting notice | UPG-2.2 |
| 9 | Return three weeks after an upgrade with a module `restore_only` | The instant and the loss are stated; restored from the backup made before | UPG-1.9 |
| 10 | Power cut after each step of UPG-1.10, with a write one second before the pause | Before the commit, the previous row with that write; after it, the new row | UPG-1.10, UPG-1.11 |
| 11 | Current row and the next one withdrawn; the last one fails | Current row in service with its severe notice; the intermediate one never open | UPG-1.12, UPG-1.13 |
| 12 | Every release marked as pre-release; a table whose newest row is not its own tag | Row found; `ORN_UPG_UNVERIFIED` | UPG-2.4 |
| 13 | A row signed with keys that the installed trust material does not know, with its chain; with one link missing; with a lower root | Verified; refused; refused | UPG-2.5 |
| 14 | Return with every module `supported` and the provider `restore_only`; two rows passed, one `restore_only` | A restore is offered, never a change of programs only | UPG-1.9, UPG-1.15 |
| 15 | Offline and three rows behind: only the last file, then all; a row with no path | `ORN_UPG_ROWS_MISSING` naming the files; one pause; `ORN_UPG_NO_PATH` | UPG-1.16 |
| 16 | Backup disk taken out, and disk filled, during the migration | Undone from the state kept | UPG-1.17 |
| 17 | A failed upgrade with a person signed in | The session goes on after it | UPG-1.18 |
| 18 | Security row and backup on the same night; the row fails | One backup; not tried the next night; severe notice | UPG-3.2 |
| 19 | Upgrade by day, with and without a mail server | Mail 30 minutes before; the administrator is told that nobody is warned | UPG-1.4 |
