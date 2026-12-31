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
  how many minutes: for a path of several rows, the sum of their `pause_minutes`.
- **UPG-1.3.** `ornis` downloads the files of the row into the staging folder, verifies each
  (INS-1.3), and hands the row to the updater (PRC-5.2), which verifies again, each part when UPG-1.24 says. If a file fails,
  nothing is applied and the console says why (`ORN_UPG_UNVERIFIED`). Before downloading it checks
  the free space (`ORN_UPG_SPACE`).
- **UPG-1.4.** One button, a quiet hour, a warning before the pause. Until Ceyx shows notices (OPEN-4), persons are told by the page of
  NET-4.4 and, where a mail server is configured, by mail at least 30 minutes before a pause outside the quiet hour [Default]. The
  mail goes to each person with an address in the bundled provider and to the administrators whose address `ornis` knows. The console says how many
  will not be warned, that nobody will, or, with a company provider, that only administrators will.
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
  for every module (DLV-11.3), for `ornis` and for the bundled provider (UPG-1.15), returning changes only the programs, and writes the
  configuration again from the sheets of the row returned to. Otherwise it is a restore of the backup made
  before the upgrade: the screen states first the instant it goes back to and that everything after
  it is lost (`return.restore`), and BKP-5.2 and BKP-5.6 apply. Without that backup the action is not offered. The
  backup made before an upgrade is kept until the commit of the next one: BKP-1.1 neither counts nor deletes it. Its name enters `versions.json` only
  after the commit, from the journal, also when a power cut came between both. A return is recorded as `returned`.
- **UPG-1.10.** **Order of an upgrade.**
  1. The lock, the path (UPG-1.16), the room (UPG-1.17), and every file staged and verified.
  2. The pause: every service stops, in the order of PRC-2.4, and is held (PRC-7.3).
  3. The backup, verified (BKP-1.6). BKP-1.4 does not apply: no module works for persons while it is made, so nothing written
     is missing from it. A module whose `backup.while` is `running` is started for `ornis` only (PRC-7.8). Then the backup helper copies the state from
     before (UPG-1.17).
  4. The updater and the helpers, then `ornis`.
  5. For each module, in the order of UPG-1.20: the program, the configuration changes (DLV-11.4) and the migration (DLV-11.2).
  6. Each service starts for `ornis` only (PRC-7.8), and answers its probe.
  7. The commit: one durable entry in the journal of the updater.
  8. The services open to persons.
- **UPG-1.11.** **One point of no return.** Before the commit, any failure or power cut undoes the whole upgrade,
  the state first and the programs last, with `ORN_UPG_FAILED` naming the step and the module. After it, nothing is undone by
  itself, because a person may have worked: a service that fails has the actions of ADM-5.2. The entry of the updater alone
  decides which of both applies; the journal of `ornis` follows it.
- **UPG-1.22.** **Steps that changed.** When the steps of an upgrade are not the same in the `ornis` of both rows, PRC-7.10 leaves its journal unsettled.
  Before the commit, the updater then undoes the upgrade, `ornis` included, and the previous `ornis`, whose steps they are,
  ends the task. After the commit, the new `ornis` has nothing to do or undo: it writes the entry of the record and removes
  the journal and the hold. Every row keeps being able to do both with the journals of the rows in its `upgrades_from`.
- **UPG-1.12.** The previous row of an upgrade is the row in service when it began, never an intermediate one.
  The updater records it before step 4, and one backup serves for the whole upgrade.
- **UPG-1.13.** An automatic undo MAY return to a withdrawn row and open its services, with the severe
  notice of UPG-2.3: an installation that worked is not closed because its fix failed. Returning later to a withdrawn row states
  the advisory and is confirmed (ACS-3.5).
- **UPG-1.14.** **The updater changes itself** by replacing one stable link in one durable step, and keeps
  its previous version until the commit. A start step of the system, which no upgrade replaces before its commit, returns the
  previous updater when the new one has not confirmed its start [To verify, on each system, in the first commit of its
  implementation]. Until the commit, ARC-1.5 applies.
- **UPG-1.15.** The table states, for each row, `downgrade` for `ornis` and for the bundled provider
  (CMP-7.3). A value that CMP-4 did not prove is `restore_only`.
- **UPG-1.16.** **Path.** The shortest one through `upgrades_from` (CMP-7.3); between equals, the one with the later
  rows. Without a path, `ORN_UPG_NO_PATH`. A file loaded by a person is verified complete before
  anything else. When the path needs other rows, `ORN_UPG_ROWS_MISSING` names each file, and nothing changes until all are loaded.
- **UPG-1.17.** **Room and way back.** Before the pause, `ornis` checks the room for the files, the programs, the
  backup and twice the durable state [Default] (`ORN_UPG_SPACE`), and that the backup folder answers (`ORN_BKP_FOLDER_ABSENT`). Until the
  commit, the state from before stays on the disk of the installation, and an undo uses it without the backup folder: a copy of the durable places, the
  configuration and the secrets of every service, that only the backup helper opens (PRC-5.6). The undo puts it back when step 4 had begun, and copies
  it, never moves it, so that an undo cut short begins again. It is deleted after the commit or the undo, also at a later start. The
  verified files of the previous row are kept until the next upgrade.
- **UPG-1.18.** BKP-5.6 does not apply to an undo before the commit: nobody could change an access since the pause,
  so the sessions stay valid.
- **UPG-1.19.** **Several rows of one version of C6** (UPG-1.24). Steps 5 and 6 run for each row of the path, in order, and the services stop again between two rows. Step 4 runs once, with the
  `ornis`, the updater and the helpers of the last row. Every other step runs once. A module reads no state but that of the rows of the path.
- **UPG-1.20.** **Order and time of step 5.** First the tools, in byte order of their names; then the bundled provider, which migrates by itself when it
  starts; then Accipiter, Ceyx and Nucifraga. Each command and each start of steps 5 and 6 may last 60 minutes [Default], in place of the time of
  PRC-2.6; after them, the step has failed. The screen shows the time passed.
- **UPG-1.21.** **An undo is no tampering.** Accipiter may have sealed what the undo then removes. So, before it undoes step 6, `ornis` writes in its record
  and in the outside copy of the seals the undo and the instant of the pause. A gap between the seals and the audit that begins at that instant is
  shown as a known undo, as BKP-5.2 does with a restore. Without an answer from outside, the undo goes on, and it is sent when there is one.
- **UPG-1.23.** **The files of `ornis`.** Its state is data: the new `ornis` takes it to its own form during step 4, and an undo returns it as it was
  (RDM-4.17). `ornis.toml` is not converted (RDM-4.14): step 1 reads it as the new version does and, when it is not valid there, stops before any
  change with the errors of CFG-1.5, so that the person corrects it by hand.
- **UPG-1.24.** **Each row is read by its own `ornis`.** An `ornis` reads one version of C6 (DLV-1.11), so it never reads the sheets of another row:
  1. **Before the pause.** The files of the `ornis` of the new row come first and are verified (CMP-6). `ornis` then runs that program from the staging folder, as `ornis row-plan --form 1`, with the folder of
     the sheets, already compared with `rows[].sheets` (CMP-1.5), and a copy of `ornis.toml`. It opens no connection, writes nothing and reads nothing else of the installation. It has 60 seconds [Default] each time.
  2. **Its answer** is one JSON object: `{"form":1,"files":[{"module","name","sha256","bytes"}],"problems":[{"code","es","en"}]}`. `files` are those of this platform that the sheets name, the ones to download and
     compare; `problems` are what stops the upgrade, with their texts already in both languages, because the present one does not know them: a sheet that is not valid, or `ornis.toml` (UPG-1.23).
     Every `ornis` answers the form of each row of its `upgrades_from`. Without an answer in that form, `ORN_UPG_ORNIS_FAILED`, and nothing changed.
  3. **The updater.** The present one verifies and installs only the `ornis` of the row, its updater and its helpers (step 4 of UPG-1.10). The new one verifies again each file of the modules, with their sheets,
     before it installs it in step 5.
  4. **An undo reads no sheet.** Before step 4, the journal holds every place, program and service that the undo needs, and the previous `ornis` starts its own services. A return (UPG-1.9) and the restore of a
     backup of another row (BKP-5.3) follow points 1 to 3 with the `ornis` of the row that they go to.
  5. **A path with two versions of C6.** `rows[].delivery_contract` says it before anything is downloaded. The path is then done in parts, each of rows of one version and each a whole upgrade, with its backup and
     its commit; the first row of another version begins the next part. The person presses one button, and the time stated is the sum. The services stay closed between two parts. When a part fails, the
     installation stays in the last row committed, and opens it, withdrawn or not, as UPG-1.13 states.

## UPG-2 Finding a new row

- **UPG-2.1.** Once a day, at a random minute of the 60 before the quiet hour, `ornis` reads the compatibility
  table attached to the latest release of `ornis` (UPG-2.4) and its signature, verifies it (DLV-14.10,
  CMP-6), and sends nothing about the installation; the request carries a fixed generic user
  agent with no version (EXP-6.2). A check missed runs at the next start (PRC-4.2).
- **UPG-2.2.** `ornis` keeps the highest table it has verified and refuses a lower one (`ORN_UPG_TABLE_OLDER`). What it knows of versions is in `versions.json`:
  `{"version":1,"last_check":"<instant>" or null,"failed_row":"<version>" or null,"kept_backup":"<file name>" or null}`, where `last_check` is
  the last that succeeded. When the file is missing, every value is `null`.
  The highest is that whose newest row names the latest `ornis`. When no check has succeeded for 14
  days [Default], a lasting notice says so. The first start makes the first check when the computer
  is online and says when a later row exists. An offline installation learns of a
  withdrawal only when a new file is loaded; SEC-4 states it.
- **UPG-2.3.** When the current row is withdrawn, a severe notice says so with the row that fixes
  it.
- **UPG-2.4.** The latest release is the one with the highest version among the published releases of
  `ornis` that have a table and its signature, pre-releases included, read from their list: what GitHub calls "latest" leaves out every
  pre-release [Verified: GitHub documentation and this repository, 2026-12-23]. Its table is accepted only with the signer of CMP-6 for the tag of that
  version, and only when its newest row is that version (`ORN_UPG_UNVERIFIED`).
- **UPG-2.5.** **Changes of the signing root.** Every release of `ornis` and every upgrade file carry the whole
  chain of root metadata of Sigstore, from the first root that any published `ornis` embeds to the current one. Before it verifies a
  row, the updater walks the chain from its own root, each version signed by the threshold of the one before and by its own, as the
  specification of TUF states, and uses the `trusted_root.json` it reaches. It never uses a root or a timestamp of a lower version than the highest that it used
  (TEC-5.3): when a file brings a lower one, it goes on with its own, so an earlier row is still verified for a return or a restore. An old
  installation can always verify the row that brings its fixes. The release also attaches the chain as `ornis-<version>-trust.tar`, an uncompressed tar of that
  folder: when a table does not verify, `ornis` downloads it, walks the chain and verifies the table once more.

## UPG-3 Night-time security rows

- **UPG-3.1.** The first start offers, recommends and selects applying security rows by themselves
  at the quiet hour. A row is a security row only when its `security_only` is `true` (CMP-7.3). During the
  day after, the console shows above the state what was applied, from the record; it is not a notice (NTC-1.1).
- **UPG-3.2.** At the quiet hour the order is: the security row, then the backup of the day. An
  upgrade that ended well that day has made its backup, so no other is made. A task that finds the lock taken waits at most 60 minutes [Default];
  then it counts as missed. After a row failed, or a person returned from one, no row up to that one (`failed_row`) is
  applied by itself. When it failed at night, a severe notice asks for a person, until an upgrade ends well.

## UPG-4 Commitment

- **UPG-4.1.** `ornis` publishes the row with the fix within 7 days of a severe fault and within 30
  days of any other, counted from the release of the fixed module, or from the disclosure for the
  bundled provider [Maintainer, decision 1]. The commitment binds `ornis`, not the customer.
- **UPG-4.2.** Only the `current` row receives fixes (RDM-4.7). A withdrawal is published as a new
  patch release within the same days.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_UPG_UNVERIFIED` | UPG-1.3, UPG-2.4, INS-1.10 | A file of the row failed verification |
| `ORN_UPG_SPACE` | UPG-1.3, UPG-1.17 | Not enough room for the upgrade |
| `ORN_UPG_TABLE_OLDER` | UPG-2.2 | The table is older than the one already verified |
| `ORN_UPG_FAILED` | UPG-1.11 | A step failed; the upgrade was undone |
| `ORN_UPG_NO_PATH` | UPG-1.16 | No tested path leads to the row |
| `ORN_UPG_ROWS_MISSING` | UPG-1.16 | The path needs rows that are not loaded |
| `ORN_UPG_ORNIS_FAILED` | UPG-1.7, UPG-1.24 | The new `ornis` did not answer; undone, or not begun |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | One file of the next row with a wrong signature | Nothing applied; cause stated | UPG-1.3 |
| 2 | Step 3 fails | Previous row back | UPG-1.5 |
| 3 | Three rows behind, one withdrawn in between | Applied in order; no service open on the withdrawn row | UPG-1.6, UPG-1.8 |
| 4 | New `ornis` that never answers; new updater that never answers; power cut while either is replaced | The old ones back; `ornis` within 120 s | UPG-1.7, UPG-1.14 |
| 5 | Capture of the daily check on two installations of different versions | The list, the table and its signature, and nothing else; the same bytes from both | UPG-2.1 |
| 6 | A replayed older table | `ORN_UPG_TABLE_OLDER` | UPG-2.2 |
| 7 | Security row at night, nobody present; the console that day and the day after | Applied; what was applied is shown; no longer | UPG-3.1 |
| 8 | Fifteen days without a successful check | Lasting notice | UPG-2.2 |
| 9 | Return three weeks after an upgrade with a module `restore_only` | The instant and the loss are stated; restored from the backup made before | UPG-1.9 |
| 10 | Power cut after each step of UPG-1.10, with a write one second before the pause | Before the commit, the previous row with that write; after it, the new row | UPG-1.10, UPG-1.11 |
| 11 | Current row and the next one withdrawn; the last one fails | Current row in service with its severe notice; the intermediate one never open | UPG-1.12, UPG-1.13 |
| 12 | Every release marked as pre-release; a table whose newest row is not its own tag | Row found; `ORN_UPG_UNVERIFIED` | UPG-2.4 |
| 12b | A higher release without files | The one before it is the latest | UPG-2.4 |
| 13 | A row signed with keys that the installed trust material does not know, with its chain; with one link missing; an earlier row, with a lower root | Verified; refused; verified with the root already used | UPG-2.5 |
| 13b | The daily table signed with keys that the installed trust material does not know | Verified after one more download, that of the chain | UPG-2.5 |
| 14 | Return with every module `supported` and the provider `restore_only`; two rows passed, one `restore_only` | A restore is offered, never a change of programs only | UPG-1.9, UPG-1.15 |
| 15 | Offline and three rows behind: only the last file, then all; a row with no path | `ORN_UPG_ROWS_MISSING` naming the files; one pause; `ORN_UPG_NO_PATH` | UPG-1.16 |
| 16 | Backup disk taken out, and disk filled, during the migration; a power cut during that undo | Undone from the state kept, each time; no copy left | UPG-1.17 |
| 17 | A failed upgrade with a person signed in | The session goes on after it | UPG-1.18 |
| 18 | Security row and backup on the same night; the row fails; a person returns from one that ended well | One backup; not tried the next night; severe notice; not tried again either | UPG-3.2 |
| 19 | Upgrade by day, with a mail server and one person of three without an address; without a mail server; with a company provider | Mail 30 minutes before, and "1" is said; it is said that nobody is warned; that only administrators are | UPG-1.4 |
| 20 | Three rows behind, each with a migration | Each migrates, in order; one pause, one backup; the pause stated is the sum | UPG-1.19, UPG-1.2 |
| 21 | An invented tool, a provider and three services with migrations; one that lasts 50 minutes and one that never ends | The order of UPG-1.20; it goes on; `ORN_UPG_FAILED` after 60 minutes and undone | UPG-1.20 |
| 22 | Step 6 fails after Accipiter sealed outside; the same without network, then with it | A known undo, never tampering | UPG-1.21 |
| 23 | Return, only of programs, over a key that the upgrade renamed | The earlier program starts with its own key | UPG-1.9 |
| 25 | A row whose upgrade has one more step, and one whose has one less; a power cut after each step | Before the commit, the previous row works; after it, the new one; no hold left | UPG-1.22 |
| 24 | A power cut just after the commit, then a return | Restored from the backup of that upgrade, not of the one before | UPG-1.9 |
| 26 | A row without a key that `ornis.toml` has; the same after the person corrects it; a state file of the row before | Nothing changed, with the file, the line and what to write; applied; the state in the new form with nothing lost, and as before after an undo | UPG-1.23 |
| 27 | A row whose sheets are of a later version of C6; one of them not valid; an `ornis` of the row that does not answer, that answers another form, and that tries to write or to connect | Applied, and no sheet of it read by the present `ornis`; its problem shown in the language of the person; `ORN_UPG_ORNIS_FAILED` and nothing changed; the attempt fails and nothing changed | UPG-1.24 |
| 28 | Three rows behind, the last two of another version of C6; the second part fails; a power cut between the parts | Two backups and two commits with one button, closed all the time; the row of the first part open, with nothing lost; the second part goes on or that row opens, never half of both | UPG-1.24 |
| 29 | An undo after step 5, a return and a restore, each to a row of the version of C6 before | Each ends, and the later `ornis` never read those sheets | UPG-1.24 |
