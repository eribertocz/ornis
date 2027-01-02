# Backup, restore and moving

## Purpose

A backup is one instant of the whole installation, encrypted, signed, verified and tested every
week. Moving to another computer is restoring a backup (PRI-11). This file states both, and the
outside copy of the audit seals that protects a single computer.

## Depends on

[`../delivery/runtime.md`](../delivery/runtime.md) (DLV-9, DLV-10), [`notices.md`](notices.md)
(NTC), [`processes.md`](processes.md) (PRC-4, PRC-7), [`access.md`](access.md) (ACS-3.5).
Standard: the age file format (age-encryption.org/v1).

## BKP-1 What and when

- **BKP-1.1.** One backup per day, at the quiet hour (PRC-4.1). Kept: the last 7 daily and 4 weekly
  [Default]; the administrator can change both. Only good backups (BKP-1.6) count, one made with
  "Back up now" like any other. Daily: the last good one of each of the latest 7 days that have one.
  Weekly: the last good one of each of the latest 4 ISO weeks that have one, before those days. Days
  and weeks are those of PRC-4.3. Old backups are deleted only after a new good one, failed ones then
  too; `ornis` deletes only files whose name and `installation` are its own. The one just made always stays. One of a later instant than it, because the clock
  was ahead, does not count and is not deleted until the clock passes it.
- **BKP-1.2.** "Back up now" makes one at once.
- **BKP-1.3.** A backup holds, for one instant: the durable places of every module, by its method
  (DLV-10.1), copied as opaque files that `ornis` never parses; the state of the bundled provider;
  the configuration of `ornis`; its record (ADM-6); the sealed root key of the local authority
  (NET-2.9); and the secrets. State and secrets are read and written through the backup helper
  (PRC-5.6).
- **BKP-1.4.** **Coherent instant.** A module whose `backup.while` is `running` or `both` (DLV-10.8), or that has no durable place, needs no pause. When
  one of the installation needs it, `ornis` stops the services in the order of PRC-2.4, the provider excepted, backs up each module, and starts them
  again; one that is `running` is started for `ornis` only (PRC-7.8) for its command. They start as soon as what each module gave is in its exchange folder: the encryption, the
  writing and the check go on without a pause. A cleaning that fails never keeps them stopped: it is tried again later. The pause is stated before (EXP-2.3).
- **BKP-1.5.** Before a backup, `ornis` checks that the folder has room for it; otherwise it refuses
  with `ORN_BKP_SPACE` and a severe notice. A lasting notice appears when the folder has room for
  fewer than 3 more backups.
- **BKP-1.6.** A backup counts as good only when `commands.verify_backup` of every module, and the
  checksums of every other part, pass. An incomplete one is marked failed (`ORN_BKP_INCOMPLETE`)
  and gives a severe notice.
- **BKP-1.7.** When the folder cannot be reached, for example a disk taken out, the backup fails with
  `ORN_BKP_FOLDER_ABSENT` and `notice.backup-folder-absent`. `ornis` never writes elsewhere in its place, nor makes the
  folder again: another disk may have taken the letter or the place of the first. Once the disk is back, the next backup works, and
  the notice goes, without anybody starting anything again. On Linux the unit of `ornis` hides `/home`, `/root` and `/run/user`, so a disk mounted below one of them after its start is not seen: when that is where the
  folder is and a backup is due, `ornis` asks the updater to start it again, at the quiet hour, at most once a day and never while a task runs, and then makes the backup.
- **BKP-1.8.** **Another folder, or fewer backups.** A new folder is checked as at the first start (PRC-5.2) before anything changes. The backups of the
  earlier folder stay there: `ornis` neither moves nor deletes them, and the page says where they are. Until the new folder holds a good backup, the page
  and the notice `notice.backup-none-in-folder` offer "Back up now". The numbers go from 1 to 31 daily and from 0 to 52 weekly. The page says how much room
  they need, by the size of the last good backup. With fewer, it says before the confirmation (ACS-3.5) how many are deleted, and they are deleted after the next good backup (BKP-1.1).

- **BKP-1.9.** **What `ornis` knows of its backups** is in `backups.json`, in the state folder (PRC-7.4): `{"version":1,"folder":{"path":"<path>","identifier":"<32 hexadecimal digits>"} or null,"backups":[{"instant":"<instant>",
  "folder":"<path>","bytes":<number>,"sha256":"<digest>","outcome":"good" or "failed","code":"<code>" or null,
  "check_code":"<64 hexadecimal digits>" or null,"kind":"backup", "archive" or "partial","recovery":"<SHA-256 of the text of its recipient>" or null}],"tested":{"instant":"<instant>","backup":"<instant>","outcome":"good" or "failed"} or null,"offered":"<instant>" or null,"paused":["<service>"]}`.
  `kind` tells a backup from an archive of BKP-5.2, whole or partial (BKP-5.13), and the name of the file follows from it and from the instant. `check_code` is the fingerprint of BKP-2.3 and `recovery` says for which recovery key it was made; the backup helper tells both, and they are `null` in one that failed. `offered` is the last notice of BKP-3.2, and `paused` what a pause has still to start again. `ornis` deletes only a file that this list names and whose content has that digest.
- **BKP-1.10.** **Which folder it is.** When a folder is chosen, `ornis` writes in it `ornis-folder.json`, `{"version":1,"identifier":"<32 hexadecimal digits>"}`, drawn at random, and keeps the same in `backups.json`. Before each use both are
  compared, and with another or none the folder is not there (BKP-1.7): another disk may hold an `ornis-backups` of its own. The file says nothing of the installation, and proves nothing against somebody who has the disk: that is
  the work of the signature.
- **BKP-1.11.** **The parts of `ornis`.** `ornis`: `configuration/` and `state/`, without `task.json`, `hold.json`, `pause.json`, `lock`, `run.lock` and `reserve`, which are of the task that runs. `record`: `record.jsonl` and `record-head.json`, both of one instant, from a copy that `ornis` makes in its own exchange folder with no entry written meanwhile. `authority`:
  `root.pem` and `root-key.age`, which the backup helper asks of the issuing helper, and nothing without a local authority. `secrets`: a folder for each owner, the helpers included. `provider`: what its own command of export writes while it
  runs, by the method `commands`, and nothing when it is off.

## BKP-2 Format, encryption and signature

- **BKP-2.1.** A backup is one file `ornis-backup-<instant>.age`, with the instant in UTC as
  `YYYYMMDDTHHMMSSZ`: an uncompressed tar with, in this order, one folder per part, `manifest.json`,
  which lists every file with its SHA-256, the row of the compatibility table and the instant, and
  `manifest.sig`. The backup helper builds and encrypts it. It opens with the standard age tool.
  A restore reads the file twice: the first pass writes nothing and checks the signature and every
  checksum; the second writes, checking each file again before it takes its place.
- **BKP-2.2.** It is encrypted to two post-quantum recipients of `age` (`age1pq1…`, ML-KEM-768 with X25519), so that a backup copied
  today is not opened by a quantum computer of tomorrow; one of the older kind is never used, and a file made for one is refused: the **installation key**, whose identity is
  a secret on the computer (SEC-2), used for the tests and automatic returns; and the **recovery
  key**, whose identity is shown once at installation and stored nowhere, used when the computer
  is lost. The key is shown in numbered groups of 4 characters, and the administrator
  confirms it by typing one group chosen by `ornis`, never of the fixed beginning nor the last one. Until then
  it may be seen again, held only in memory. The page shows it covered; the person uncovers it, and may copy it with a button that says to keep it
  in a password manager. While the group is asked, the key is covered. Its page sends `Cache-Control: no-store`, offers a printable sheet, and never puts the key
  in an address.
- **BKP-2.3.** `manifest.json` is signed with the backup signing key, a secret of the installation.
  The printable sheet holds the SHA-256 fingerprint of its public key beside the recovery key, and one QR
  code with both, which the page draws itself: the text `ORNIS1:<recovery key>:<fingerprint>`, with the fingerprint in 64 upper-case
  hexadecimal digits, all in the characters of the alphanumeric mode, so that the code is as large as it can be. The sheet says to scan it only from Ornis.
- **BKP-2.8.** **The backup helper makes both keys.** It makes the recovery key, answers it to `ornis` once, to be shown, and keeps only its public half; the installation key never leaves it. While `ornis` has not said that a person confirmed the first
  one (BKP-2.2) it may make another, which replaces it. After that it refuses, but for the rotation that BKP-2.11 allows: an `ornis` that was taken over later cannot put a key of its own, with which it would read every secret of the next backup. Before the
  confirmation no backup is made.
- **BKP-2.9.** **The recipients.** The header has exactly two recipients of `mlkem768x25519`. Beside them it may have only the lines that the format of `age` adds so that readers do not depend on its form, whose type ends in `-grease` and which encrypt to nobody.
  Any other kind, or another number, and the file is refused.
- **BKP-2.4.** Accepted risk [Maintainer, decision 5]: losing the recovery key makes the backups
  useless once the computer is lost. The console states it when the key is shown.
- **BKP-2.5.** "Rotate the recovery key" shows a new key and, after the next good backup, deletes
  every backup made for the old one, after a confirmation (ACS-3.5) that says so. Without the old key, which is the usual reason to rotate,
  NET-2.9 applies. After each good backup, every other one of its folder with another `recovery` (BKP-1.9) is deleted, whatever BKP-1.1 keeps, an archive of BKP-5.2 too, also when a cut came in between. Those of an earlier folder (BKP-1.8) are not
  touched, because its disk may not be there: the outcome names that folder and says that its backups still open with the earlier key.
- **BKP-2.11.** **Who allows a new recovery key.** Once there is a confirmed key, the backup helper makes another only with one of these two, which it checks by itself:
  1. **The key in use.** The console asks for it, scanned from the sheet or typed as in a restore, and the helper compares it with the recipient that it keeps. Another one is refused (`ORN_BKP_KEY_WRONG`) and nothing changes.
     Whoever has it can already read the backups, so it gives nothing new.
  2. **An administrator of the computer**, when that key is lost: `ornis allow-new-recovery-key`, on the computer of the installation, or on the host in the server door. On Windows the box "Run" of the system is enough, and it asks by itself for the
     permission of an administrator, in the dialog of the system, and keeps its window open until the person closes it. It says what will follow (NET-2.9) and asks once. The helper has a second call for this alone, with this one operation, only on a connection whose
     caller the system reports as root or as an elevated administrator. It writes a line in its log, and allows one new key, once, during 15 minutes [Default], also after a restart of the helper. The console shows
     that command with a button to copy it, and goes on by itself when it is allowed.

  The new key waits beside the one in use, which stays in force until a person confirms the new one (BKP-2.2): before that, a cut or a cancellation leaves everything as it was, and the one that waits is deleted, at the latest at the end of
  the task. Until the confirmation, the same permission also makes another that replaces the one that waits. With the confirmation, the root key is sealed to the new one first (NET-2.9), and then the helper puts it in force; what is
  cut between the two is finished at the next start, without asking for any key. The next backup is encrypted to the new one, and only a good one deletes the earlier ones (BKP-2.5). The key typed is held only in memory, and forgotten
  when the task ends. An `ornis` that was already taken over still sees the key that a person types and the one that it shows: BKP-2.11 stops it from doing this alone. The rotation is recorded (ADM-6.1), saying which of the two allowed it, and is a severe notice to every administrator (`notice.recovery-key-changed`), solved when one marks it as reviewed, which is an entry of the record.
  The command reads one line: `yes`, `y`, `sí`, `si` or `s`, in capitals or not, is yes, and anything else is no. Its exit code is 0 when it is allowed, 1 when it is not, and 2 with wrong arguments.

- **BKP-2.7.** **Names that travel.** A backup fails, naming the file (`ORN_BKP_INCOMPLETE`), when a
  path cannot exist on every platform: a component that is `..`, that holds a backslash, a colon, any
  of `<>"|?*` or a control character, that ends in a dot or a space, that is a reserved device name of
  Windows, or that differs from another only in case. A file with more than one hard link is refused
  as a link is (PRC-5.6). So is a component of more than 255 bytes, a path of more than 4 096, and a name that is not UTF-8. A restore applies the same checks.
- **BKP-2.10.** **Its limits.** A manifest has at most 64 MiB. The backup fails as soon as the files found would pass it, naming the part (`ORN_BKP_INCOMPLETE`), and the reader stops at the same limit
  before it has the manifest, so the memory that a backup takes does not depend on who wrote it. A file that changes while it is read fails the backup, naming the file. Windows may tell the time of a
  change only when the file is closed, so this is a help and not the proof: what makes a copy coherent is the method of the module (DLV-10.1).
  Of a file of Windows only its content is kept, without its other streams: a module that keeps state in them cannot meet DLV-10.3.
- **BKP-2.6.** Rotating the backup signing key (SEC-5.1) shows a printable sheet with the new check code only, because `ornis` no longer has the
  recovery key, which stays the same. Its QR code is `ORNIS1::<fingerprint>`: read in a restore, it fills only the check code, and the person scans the earlier
  sheet for the key; the order of the two does not matter, and the code of the sheet with the empty key wins. The code is no secret: nothing is typed to confirm it, and the console shows it again at
  any time. The new signing key signs from the next good backup after the person says that the sheet is kept; until then the earlier key signs, and a lasting
  notice says so (`notice.check-code-not-kept`). The new installation key counts from the next good backup, without a sheet. The backup helper keeps the earlier keys until it has itself checked, whole, a backup made with the new ones; until then it opens a backup with either. The backups
  made before stay valid: they open with the recovery key and are checked with the fingerprint of
  the sheet of their time, which the console names for each backup, until BKP-1.1 deletes them. The
  screen says to keep the earlier sheet until that day.

## BKP-3 Restore test

- **BKP-3.1.** Every week, `ornis` has the backup helper (PRC-5.6) open the last backup with the
  installation key in a temporary folder that only the module under test can read, checks the signature and every checksum, runs `commands.verify_backup` of every module on
  its part, and deletes the folder. It starts no module and touches nothing of the running
  installation. It needs as much free space as the backup and refuses with `ORN_BKP_SPACE`
  otherwise.
- **BKP-3.2.** Once a month a lasting notice (`notice.recovery-key-test`) offers the administrator to repeat the test with the
  recovery key, to prove that the key still opens the backups.
- **BKP-3.3.** A failed test gives a severe notice (`ORN_BKP_TEST_FAILED`).

## BKP-4 Outside copy of the seals

- **BKP-4.1.** On a single computer, the first start offers and recommends an outside copy of the
  audit seals. `ornis` does not read the audit: it configures the seals place of Accipiter through
  its published configuration (OPEN-10).
- **BKP-4.2.** The recommended choice is a public time-stamping service (RFC 3161), two of them,
  whose answers are verified against the seal. They are those of `seals.timestamp_services`, which has two of different companies [Default, verified: both gave an answer that reaches a root of
  the system, 2027-01-01]; nobody has to look for an address, and nothing is asked of them before a person turns this on. A folder on another disk or a cloud folder is
  offered as "a copy", not as independent proof, unless it is append-only storage. When neither service answers
  while they are turned on, `ORN_BKP_SEALS_UNREACHABLE`: nothing is turned on and the person may skip (BKP-4.4).
- **BKP-4.3.** The head of the record of `ornis` (ADM-6.2) is stamped with the seals.
- **BKP-4.7.** **The stamps of the record.** What is stamped is the `head` of `record-head.json`, and nothing else leaves; the seals of Accipiter stay its own (OPEN-10, BKP-4.5).
  - *When.* Once a day at the quiet hour when the record has a new entry, and after a rescue, a restore and a rotation. It pauses nobody, so a missed one runs at the next start.
  - *Which answer is right.* It is granted; it has the same digest, SHA-256 or stronger, and the same nonce; it is signed by a certificate for time stamps alone, with a chain to a root that this computer trusts, and brings its certificates, so
    that it can be checked later without asking anybody. Any other is refused and not kept. No redirect is followed, an answer has at most 64 KiB, and a question ends in 30 seconds [Default].
  - *Turning it on.* One service that answers right is enough, and the outcome names the other.
  - *Where they are.* `stamps.jsonl`, in the state folder (PRC-7.4) and so in every backup, only added to, one line for each: `{"version":1,"entry":<n>,"head":"<sha256>","instant":"<instant of the answer>","service":"<address>","token":"<base64 of the token>"}`.
    A stamp of an entry whose digest is no longer that of the record is an alteration of the record (ADM-6.5).
  - *With a folder.* A new file `ornis-seals/ornis/head-<entry>.json` with the bytes of `record-head.json`. No file is ever replaced.
  - *The last one.* The console shows when the last copy was kept outside, a stamp or a file of the folder, as `schedule.json` has it, also after `ornis` starts again. "None yet" is only for a choice that has kept none.
  - *When it stops.* After 3 days [Default] without any, `notice.outside-copy-stopped`, which goes with the next one.
- **BKP-4.4.** If skipped, a lasting notice stays until it is turned on or marked "Not wanted";
  that choice is recorded.
- **BKP-4.5.** **Every module that seals.** When the person chose a folder in BKP-4.2, each module with `outside_place` (DLV-6.9) receives a folder of its
  own in it, `<folder>/<module>`, that no other module can read or write; in the server door it is the only outside folder of its container. With time stamps alone, or
  nothing, the console names under "Backups" the modules that have no outside copy. A folder that does not answer stops no service.
- **BKP-4.6.** `ornis` writes there the note of DLV-10.10 after an undo of step 6 of an upgrade (UPG-1.21) and after a restore, before the module starts,
  or as soon as the folder answers. It creates a new file, never replaces one and follows no link, because the module can write in that folder.

## BKP-5 Restore and moving

- **BKP-5.1.** "Restore a backup" is offered at the first start of a new computer and in the
  console. It asks for the backup file, the recovery key, and the fingerprint of BKP-2.3, typed or
  scanned from the printable sheet. Spaces, line breaks and capitals are ignored when typed. The camera is
  read in the page, and no image leaves it: the permission is asked only when "Scan" is pressed, the camera stops at the first good reading, and a code
  with any other text is ignored. Typing and pasting are always beside it; without a camera, or without its permission, the page
  says so and goes to them. A photo is never asked for as a file, because it would leave the key on a disk. A signature that does not match the fingerprint is refused
  with `ORN_BKP_SIGNATURE_INVALID`; a wrong key with `ORN_BKP_KEY_WRONG`.
  *Which file.* It is on the computer of Ornis, and the browser may be on another, so a file of the browser is never asked for. The page shows the backups of the folder in use, the latest good one first and already chosen, and the archives apart. "Choose another file" asks for a
  folder of that computer, which is allowed only to be read (PRC-5.2, operation 8): the folder in use, its permission and what is kept in it stay as they are. A path that operation 8 refuses by its text is refused by `ornis` first, before it opens anything. It shows only the files of its `ornis-backups` with a name of this file: nothing else of a disk is ever listed. The name and the size are seen at once;
  the moment, the version and the address, once the key opened the file and all of it was read.
- **BKP-5.2.** A restore needs the confirmation of ACS-3.5. At the first start of a computer and
  in the rescue (ADM-5.3), where nobody can sign in, the one-time link, the recovery key and the
  fingerprint of BKP-5.1 take its place. Before it, `ornis` checks the room for the archive and for
  the restored state (`ORN_BKP_SPACE`), writes "restore
  requested" with the instant restored to the outside copy of the seals and to its record, and keeps
  the current state as an archive: a backup in the format of BKP-2, complete and verified before the
  first change, named `ornis-archive-<instant>.age`, in the backup folder. BKP-1.1 never counts nor
  deletes it; an administrator may
  delete it, confirmed (ACS-3.5) and recorded. After it, the record receives "restored to instant X", after
  every entry made after X, which it keeps (BKP-5.11). A gap between the outside seals and the restored audit is shown as
  a known restore, not as tampering, when it matches a recorded restore.
- **BKP-5.3.** A backup is restored with the row that made it (DLV-10.5), even if withdrawn, with no
  service open to persons until the installation is upgraded to a row not withdrawn (UPG-1.8). A backup of a row before 0.4.0, which has no
  upgrades, is not restored by a later one: `ORN_BKP_ROW_UNKNOWN` says how to go on: install that row on an empty computer, restore there, and then
  upgrade it, to 0.4.0 with its installer (INS-3.9).
- **BKP-5.4.** The assistant proposes the same address, so every passkey stays valid. A different
  address follows NET-1.4.
- **BKP-5.5.** Restoring over a running installation can be undone from the archive of BKP-5.2, for as long as that archive exists: the one that the last restore or undo made, in the folder in use, whose
  file has the digest of the list (BKP-1.9). When it is deleted, or that restore kept only a `partial` one (BKP-5.13), nothing is offered: an earlier archive is a backup to restore, and never the undo of what came after. The undo is a restore of the
  archive, in the order of BKP-5.7, with its own archive and with BKP-5.6, X being the instant of the archive. It asks for the confirmation of ACS-3.5 and for no key or fingerprint: the
  backup helper opens the archive with the installation key and checks that it signed it. When that key was rotated since and its earlier one is gone (BKP-2.6), it asks for the key and the fingerprint as in BKP-5.1. Before it, the page says that what was done since the restore is lost (`return.restore`).
  When an undo cannot read a part of now, it stops and asks as BKP-5.13 says; whoever goes on without that part can undo nothing more.

- **BKP-5.6.** **A restore never returns access.** Before a service opens after a restore, `ornis`
  starts the bundled provider for itself only (PRC-7.8), ends every session in it, revokes every refresh
  token, voids every one-time link but the session that drives the restore, and applies again every
  removal, deactivation, lowering and removal of a passkey (ACS-6.4) of the record made after the
  instant X. When those entries are not available, as on a new computer, the same session shows the
  list of people and roles, and the services open only after it is confirmed there. Whoever is taken off the list is deactivated before a service opens, with an entry of the record: an administrator can activate that person later. If applying
  them would leave no active administrator (ACS-3.1), the services stay held until that session
  names an existing person or creates one, as ADM-5.3 does; the removal is applied then. A key
  rotated after X (SEC-5.1) is rotated again before the services open.
- **BKP-5.7.** **Order of a restore**, the same at the first start, in the rescue and in the
  console: file, key and fingerprint; the row of the backup (PRC-5.2) with the services held; the
  archive of BKP-5.2 where there is a state; state and secrets; the trust of the restored root and
  the firewall (PRC-5.2); BKP-5.6; the services open. No new authority, administrator or recovery key
  is created. The `ornis` that began the restore finishes it before the `ornis` of an older row
  starts, and leaves it the record of the outcome. That older `ornis` first offers the upgrade when
  BKP-5.3 asks for it.
  *When it is cut or fails.* After a cut it goes on at the next start with the step that was interrupted. Before the services open, a step that fails puts the
  state of before back, a file that could not be read as it was, without asking for any key, and the outcome says that nothing changed; where there was no state, what was written is deleted and the
  restore can begin again. What was typed is only in memory, so once the backup helper has checked the whole file it keeps, in its own folder, `restore.json`: the task, the
  instant, the digest of the manifest and the key of that one file, which `age` draws for each and which opens no other, never the recovery key. Each step reads its parts from the
  file again. Beside it, `restore/` has what was there before. Both are deleted when the task ends, and neither is ever in a backup.
  What the outcome names (BKP-5.11 to BKP-5.13) is the same after a cut. A file that is no longer there is a step that fails. Waiting for a person (BKP-5.6) is no failure: the services stay held, and a new link (ADM-5.3) goes on from there.
  *Its entries.* "Restore requested" and "restored to instant X" are two entries `restore` (ADM-6.1) with `since`, the instant X, and `item`, `backup` or `archive`. The
  first has no `outcome`; the second has it.
- **BKP-5.12.** **What is after X.** When the record of now goes on from the last entry of the backup, with the same number and the same digest, "after X" is every entry with a
  higher number, whatever its instant says, because a clock can go back. When it does not, those entries are not available, and the list of BKP-5.6 is shown. For each person
  counts what holds at the end of them: a deactivation that was followed by an activation, or a lowering followed by a rise to the earlier role or more, is not applied again. What was
  given after X and is not in the backup is not given: the outcome names those persons.
- **BKP-5.13.** **When something of now cannot be read**, the archive cannot be whole. The restore stops there with everything as before, and names the part (`error.restore-unreadable`).
  Only then the page offers to go on without that part, never first and never by itself: it says which part is not kept, that everything else is, and that this restore cannot be undone
  (`restore.partial-question`), and it is confirmed again in the same way. The archive then has every part that can be read, its manifest names only those, and its `kind` is `partial`: it
  is for a person who needs something from it, a person deletes it from its folder when it is no longer needed, and no undo is offered from it, nor from an older one. A file without a part
  of its row is never restored, whoever chooses it: `ORN_BKP_INCOMPLETE`, before anything changes. Everything else is the same: a step that fails before the services
  open puts back what was there (BKP-5.7). The outcome names the file (`restore.partial-kept`).
- **BKP-5.8.** **An internal address does not enter the server door.** A backup whose `address.kind` is `internal` is refused there with
  `ORN_BKP_ADDRESS_UNSUPPORTED` before any change (INS-4.5). The text says to give that office an own domain first, where it is (NET-1.4, from 0.5.0), and
  then to make a new backup.
- **BKP-5.9.** **The modules after a restore.** After BKP-5.6 and before a service opens to persons, `ornis` starts it for itself only (PRC-7.8) and gives
  it `end_sessions` for every person removed, deactivated or lowered after X, or taken off the list that is confirmed there; then `remove_persons` for the
  removed ones (PRC-1.6). A service in which `end_sessions` is not done stays held, and the others open. A failed `remove_persons` holds nothing,
  because that person can no longer enter: it stays as a notice. For a module without the orders, the outcome says that its sessions end within the bound of ACS-4.
- **BKP-5.10.** **What an administrator must sign.** After a restore or an undo, for each module with `backup.signature_path` the console says that it only reads until an administrator
  signs there, with the link made by `ornis` from its address and that path. The notice comes from the release sheet and not from what the module says of itself, and
  an administrator closes it. The check of a restore compares what is read, never a change.
- **BKP-5.11.** **What does not go back.** Over an installation that is there, a restore puts back the modules, the provider and the rest of the state of `ornis`, and these stay
  as they are now:
  1. the keys that the helpers hold: the recovery key, the installation key, the signing key, the authority with its root and its intermediate, and the DNS permission. A
     key rotated because somebody may have it never comes into force again, no device has to trust anything again, and the sheet of now goes on being the right one. A file made for an
     earlier recovery key is opened with that key, which is then forgotten;
  2. the record, `stamps.jsonl` and `backups.json`, because they are the evidence and the list of what exists;
  3. the parts `address`, `backup` and `seals` of the configuration, which say where this computer is and where its copies go.

  The other keys of SEC-5.1 (the client secrets, the signing key of the provider and the credential on it) come back with the state, so those that the record says were
  rotated after X are rotated again (BKP-5.6), without the sheet. On a computer without an installation nothing of now exists, and everything comes from the file. What of now
  cannot be read, as after a damaged disk, comes from the file too, and the outcome names it.
  Two damages stop a restore over an installation before it changes anything: without the keys of the backup helper there is no archive (BKP-5.2), and without `backups.json` that can be read
  `ornis` does not start (`ORN_PRC_STATE_UNKNOWN`). The way out is a restore on a computer without an installation.

## Fields and codes

`manifest.json` is one JSON object, UTF-8, with these fields and no other. `manifest.sig` beside it
is the Ed25519 signature of its exact bytes, 64 bytes, with the backup signing key.

| Field | Type | Meaning |
|---|---|---|
| `manifest` | integer, `1` | The version of this format; another is refused |
| `installation` | text | `installation.name` (CFG-2) |
| `instant` | RFC 3339, UTC, seconds | The instant of BKP-1.3 |
| `row` | version | The `ornis` release of the row (CMP) |
| `platform` | platform identifier of DLV-2.2 | Where it was made |
| `parts[]` | list, in the order of the tar | One per folder |
| `parts[].name` | text | `ornis`, `record`, `authority`, `secrets`, `provider`, or the name of a module |
| `parts[].version` | version | The version of what the part holds |
| `parts[].method` | `commands`, `stopped_copy`, `none` | DLV-10.1; `none` for the parts of `ornis` |
| `parts[].files[]` | list, by path in byte order | Every file of the folder |
| `parts[].files[].path` | relative path with `/` | As BKP-2.7. One that ends in `/` is an empty folder, with `bytes` 0 and the checksum of nothing |
| `parts[].files[].bytes` | integer | Its size |
| `parts[].files[].sha256` | 64 lower-case hexadecimal digits | Its checksum |


| Code | Rule | Meaning |
|---|---|---|
| `ORN_BKP_INCOMPLETE` | BKP-1.6 | A part failed its check |
| `ORN_BKP_SPACE` | BKP-1.5, BKP-3.1, BKP-5.2 | Not enough room |
| `ORN_BKP_FOLDER_ABSENT` | BKP-1.7 | The backup folder cannot be reached |
| `ORN_BKP_KEY_WRONG` | BKP-5.1, BKP-2.11 | The key does not open the backup |
| `ORN_BKP_SIGNATURE_INVALID` | BKP-5.1 | The manifest is not signed by the fingerprint given |
| `ORN_BKP_ROW_UNKNOWN` | BKP-5.3 | The backup names a row this `ornis` does not know |
| `ORN_BKP_ADDRESS_UNSUPPORTED` | BKP-5.8 | The backup has an internal address, which the server door does not offer |
| `ORN_BKP_SEALS_UNREACHABLE` | BKP-4.2 | No time-stamping service answers |
| `ORN_BKP_TEST_FAILED` | BKP-3.3 | The weekly test failed |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Backup with every module `running` or `both`; with one that has no `backup.while` | No pause; a pause, stated before | BKP-1.4, DLV-10.8 |
| 1b | A good backup of a later date, and one that failed; then a backup, with 1 daily and 0 weekly | The new one and the later good one stay, and the rest go as always | BKP-1.1 |
| 1c | A backup with a pause whose writing takes long; one whose cleaning fails | The services run while it is written; they run, and the cleaning is tried again | BKP-1.4 |
| 1d | Entries of the record written without rest during a backup | Good, and its record and head agree | BKP-1.11 |
| 2 | `age -d -i <recovery> backup.age \| tar -t` on each platform, with `age` 1.3 or later | Lists the manifest and parts | BKP-2.1 |
| 2a | The header of a backup and of the sealed root key; a backup whose header has a recipient of the older kind | Only `mlkem768x25519`; Refused, and nothing is restored | BKP-2.2, NET-2.9 |
| 2b | The printed sheet read with a phone and with a computer: straight, turned, in poor light; a code of another product; the camera refused | Key and fingerprint filled in; ignored; the page says so and typing works | BKP-2.3, BKP-5.1 |
| 3 | A backup built with the public recipient by someone else | `ORN_BKP_SIGNATURE_INVALID` | BKP-2.3, BKP-5.1 |
| 4 | One module's `verify_backup` fails | Failed backup; severe notice | BKP-1.6 |
| 5 | Weekly test | No port, file or process of the running installation changes | BKP-3.1 |
| 6 | Folder with room for one backup | `ORN_BKP_SPACE` before writing | BKP-1.5 |
| 6b | Seven nights that fail after a week of good backups | The seven good ones stay | BKP-1.1 |
| 6c | The disk of the folder taken out, then connected | `ORN_BKP_FOLDER_ABSENT`; the notice goes after the next good backup | BKP-1.7 |
| 6d | Another disk took the letter or the place of the disk of the folder | `ORN_BKP_FOLDER_ABSENT`; nothing is written on it | BKP-1.7 |
| 6m | On Linux, a disk mounted after the start of `ornis`, away from those three folders and below `/home` | Used with no start; used after one start, at the quiet hour | BKP-1.7 |
| 6d | On Linux, a module writes `..\..\x`, `a:b`, `CON`, and `A` beside `a` | Each fails naming the file | BKP-2.7 |
| 6e | Another disk in the same place, with an `ornis-backups` of another installation | `ORN_BKP_FOLDER_ABSENT`; none of its files is changed or deleted | BKP-1.10 |
| 6f | A file of the name of a backup that `backups.json` does not name, and one that it names with other content; then the deletion of the old ones | Both stay | BKP-1.9 |
| 6g | A backup and the list of its parts, with and without a local authority and a provider | Exactly the files of BKP-1.11 | BKP-1.11 |
| 6h | `ornis` asks for another recovery key before and after the confirmation; a backup before it | Made, and the first no longer counts; refused; refused | BKP-2.8 |
| 6i | A header with the line of `-grease`; one with a third recipient, with one alone, and with one of the older kind | Opened; refused, three times | BKP-2.9 |
| 6j | A component of 256 bytes, a path of 4 097 and a name that is not UTF-8 | Each fails naming the file | BKP-2.7 |
| 6k | A module with so many files that the manifest passes 64 MiB; a stream of the same kind given to the check | Fails naming the module, with the good backups untouched; refused; both within the memory of the helper | BKP-2.10 |
| 6l | A file that is written again, with the same size, while it is read | Fails naming the file | BKP-2.10 |
| 7 | Restore without a fresh sign-in | `ORN_ACS_CONFIRMATION_REQUIRED` | BKP-5.2 |
| 8 | Restore to yesterday | Outside seals show the recorded restore; archive kept; later record entries present | BKP-5.2 |
| 9 | Move to a new computer, same address | Every passkey works; same audit chain | BKP-5.4 |
| 10 | Restore on another platform | Same state | DLV-10.3 |
| 11 | A person removed on Tuesday; restore to Monday, same computer | Still removed; every session, refresh token and link of Monday refused | BKP-5.6 |
| 12 | The same restore on a new computer | List of people shown; no service open before it is confirmed | BKP-5.6 |
| 13 | Restore with the bundled provider broken, through the rescue | Restored with the link, the key and the fingerprint | BKP-5.2, ADM-5.3 |
| 14 | Rotate the signing key; restore a backup made before and one made after | Each restores with the sheet of its time | BKP-2.6 |
| 14b | Rotate the signing key and close the page; a backup; then say that the sheet is kept; another backup | Lasting notice; signed with the earlier key; signed with the new one | BKP-2.6 |
| 14c | In a restore, scan the sheet of the check code and then the earlier sheet, and the other way round | The key of the earlier sheet and the check code of the new one, both times | BKP-2.6 |
| 15b | Another folder; one without room; fewer backups, confirmed and cancelled | The earlier files stay, and the notice goes after a good backup; refused and nothing changed; deleted only after the next good one; none deleted | BKP-1.8 |
| 15 | Rotate the recovery key | New key shown; old backups deleted only after the next good one | BKP-2.5 |
| 15c | A new recovery key asked with the key in use, with that of another installation, and with none; `ornis allow-new-recovery-key` run by an administrator, by another person and by the account of `ornis` | Made; `ORN_BKP_KEY_WRONG` and nothing changed; refused; allowed once; refused; refused | BKP-2.11 |
| 15d | After that command: two new keys confirmed one after the other; one asked after 15 minutes; one after a restart of the helper in that time | Only the first; refused; made | BKP-2.11 |
| 15e | A rotation cut before the confirmation, between the new seal of the root key and the helper, and before the next backup | The key in use as before and no other; the new one everywhere, without asking for a key; the earlier backups there, and they open with their key | BKP-2.11, BKP-2.5 |
| 16 | Undo a restore over a running installation | State of the archive back | BKP-5.5 |
| 16b | Both time-stamping services without answer at the first start | `ORN_BKP_SEALS_UNREACHABLE`; the step can be skipped, with its lasting notice | BKP-4.2 |
| 16c | The recommended choice turned on in an installation whose configuration names no service; a folder turned on, one copy made, and `ornis` started again | The two of the default are asked, and no other; the instant of that copy | BKP-4.2, BKP-4.7 |
| 17 | First start that skips the outside copy; then a time-stamping service whose answer does not match the seal | Lasting notice; answer refused | BKP-4.2, BKP-4.4 |
| 17b | An answer with another nonce, with another digest, of a certificate for something else, of a root that is not trusted, cut, of 65 KiB, with a redirect, and one that never ends; one of the two services right | Refused, and nothing kept, each time; turned on, naming the other | BKP-4.7 |
| 17c | The record written again with a chain that is right, after a stamp | The severe notice of an altered record | BKP-4.7, ADM-6.5 |
| 17d | No service answers for 3 days, and then one does | The notice, and it goes | BKP-4.7 |
| 14d | A rotation of the signing key and of the installation key, and a backup that fails, one that is cut and one that is good | The earlier keys open and sign until the good one is checked by the helper; then only the new ones | BKP-2.6 |
| 15f | Backups with the earlier recovery key in the folder in use and in an earlier one; then a good one with the new key, cut before the deletion | Deleted at the next look; the others stay, and the outcome names their folder | BKP-2.5 |
| 18 | On Monday A is the only administrator; on Tuesday A names B and B removes A; restore to Monday | Services held until an administrator is named or created; then A removed | BKP-5.6 |
| 19 | A passkey removed and a key rotated after X | The passkey is refused; the key is rotated again | BKP-5.6 |
| 20 | Restore at the first start of a new computer | Steps in the order of BKP-5.7; one authority, one recovery key, those of the backup | BKP-5.7 |
| 21 | A backup of 0.3.0 given to 0.4.0 | `ORN_BKP_ROW_UNKNOWN` with that way; nothing changed | BKP-5.3 |
| 22 | In the server door, a backup with an internal address, and one with an own domain | `ORN_BKP_ADDRESS_UNSUPPORTED`, nothing changed; restored | BKP-5.8 |
| 23 | Two modules with `outside_place`, one without it; one of them reads and writes in the folder of the other | Two folders; the third named in the console; refused | BKP-4.5 |
| 24 | An undo with a link of the name of the note planted by the module; the folder without answer | The target untouched; written when it answers | BKP-4.6 |
| 25 | A person with an open session removed after X, then a restore; the same with a module that fails `end_sessions` | Never enters again; that service held, the others open | BKP-5.9 |
| 26 | A restored module that answers that it is ready and writable, with `signature_path` in its sheet | The notice is shown | BKP-5.10 |
| 27 | A backup of Monday; on Tuesday the recovery key and every other key rotated; restore to Monday with the key of Monday, on the same computer | Restored; the recovery key, the sheet, the root and the check code of Tuesday stay in force; the next backup opens with the key of Tuesday and not with that of Monday; the client secrets and the signing key of the provider are neither those of Monday nor those of Tuesday | BKP-5.11, BKP-5.6 |
| 28 | The folder of the backups changed and two backups made after X; restore to X | The folder of now, with both backups in the list; the record continues its chain and every stamp is still right | BKP-5.11 |
| 29 | A restore undone; a person removed between the restore and the undo; the keys rotated and a good backup made in between; the archive deleted | The state of before; still removed; asks for the key and the fingerprint; the undo is not offered | BKP-5.5 |
| 29b | A restore, its undo, and the archive of the undo deleted; a whole restore and then a partial one | No undo is offered in either, and the earlier archive is in the list of backups | BKP-5.5, BKP-5.13 |
| 29c | A restore with the folder A, then the folder B and another restore, then the folder A again | No undo is offered | BKP-5.5 |
| 29d | Another folder looked at from the page of a restore, and `ornis` started again; a path of another computer, a relative one and one with `..` | The next backup is made in the folder in use; refused, and nothing was opened | BKP-5.1, PRC-5.2 |
| 30 | A step of a restore that fails, in each step before the services open; the same where there was no state; the link expired while the list of people waits | The state of before, with its keys; an empty computer that can begin again; a new link goes on from the list | BKP-5.7 |
| 31 | A person removed after the backup with the clock set back a day; one deactivated and activated again; one lowered to Reader and raised to Author, who was Administrator in the backup; one invited after it | Removed; active; Author; named in the outcome, and not there | BKP-5.12 |
| 32 | A record that does not go on from that of the backup | The list of the people is shown, and no service opens before it is confirmed | BKP-5.12 |
| 33 | The computer cut after each step of a restore, and the disk of the backup taken out during one; then every file of the helper and the next backup read | It goes on without a key; the state of before; no recovery key, and nothing of `restore.json` or `restore/` in the backup | BKP-5.7 |
| 34 | A backup signed by an earlier key of this installation; one signed by a key that the updater did not record, with its fingerprint given; `ornis` asks to record a key | Restored; `ORN_BKP_SIGNATURE_INVALID`; refused | PRC-5.2, BKP-5.1 |
| 35 | A restore over an installation whose provider has a damaged database, in the console and through the rescue: at the first request, after "go on", and with a later step that fails | Refused naming the provider, and nothing changed; restored, with every other part in a `partial` archive and no undo offered; the state of before | BKP-5.13, ADM-5.3 |
| 36 | A `partial` archive chosen as the file of a restore; on an empty computer, an administrator created while the restore waits, and then a cut; a damaged `keys.json` or `backups.json`, and a step that fails after the state took its place | Refused, and nothing changed; the list of the people is shown again before any service opens; both files byte for byte as before | BKP-5.13, BKP-5.12, BKP-5.7 |
