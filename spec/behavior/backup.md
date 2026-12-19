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
  [Default]; the administrator can change both.
- **BKP-1.2.** "Back up now" makes one at once.
- **BKP-1.3.** A backup holds, for one instant: the durable places of every module, by its method
  (DLV-10.1), copied as opaque files that `ornis` never parses; the state of the bundled provider;
  the configuration of `ornis`; its record (ADM-6); the root key of the local authority (NET-2.3);
  and the secrets.
- **BKP-1.4.** **Coherent instant.** Modules whose method is `commands` and works while running are
  backed up without a pause. Otherwise `ornis` pauses the entries (Ceyx, Nucifraga), then
  Accipiter, backs up each module, and starts them in the opposite order. The pause is stated
  before (EXP-2.3).
- **BKP-1.5.** Before a backup, `ornis` checks that the folder has room for it; otherwise it refuses
  with `ORN_BKP_SPACE` and a severe notice. A lasting notice appears when the folder has room for
  fewer than 3 more backups.
- **BKP-1.6.** A backup counts as good only when `commands.verify_backup` of every module, and the
  checksums of every other part, pass. An incomplete one is marked failed (`ORN_BKP_INCOMPLETE`)
  and gives a severe notice.

## BKP-2 Format, encryption and signature

- **BKP-2.1.** A backup is one file `ornis-backup-<instant>.age`: an uncompressed tar holding one
  folder per part and `manifest.json`, which lists every file with its SHA-256, the row of the
  compatibility table and the instant. It opens with the standard age tool.
- **BKP-2.2.** It is encrypted to two X25519 recipients: the **installation key**, whose identity is
  a secret on the computer (SEC-2), used for the tests and automatic returns; and the **recovery
  key**, whose identity is shown once at installation and stored nowhere, used when the computer
  is lost. The administrator confirms the recovery key by typing 4 of its characters chosen by
  `ornis`. Its page sends `Cache-Control: no-store`, offers a printable sheet, and never puts the key
  in an address.
- **BKP-2.3.** `manifest.json` is signed with the backup signing key, a secret of the installation.
  The printable sheet holds the SHA-256 fingerprint of its public key beside the recovery key.
- **BKP-2.4.** Accepted risk [Maintainer, decision 5]: losing the recovery key makes the backups
  useless once the computer is lost. The console states it when the key is shown.
- **BKP-2.5.** "Rotate the recovery key" shows a new key and, after the next good backup, deletes
  every backup made for the old one, after a confirmation (ACS-3.5) that says so.

## BKP-3 Restore test

- **BKP-3.1.** Every week, `ornis` opens the last backup with the installation key in a temporary
  folder, checks the signature and every checksum, runs `commands.verify_backup` of every module on
  its part, and deletes the folder. It starts no module and touches nothing of the running
  installation. It needs as much free space as the backup and refuses with `ORN_BKP_SPACE`
  otherwise.
- **BKP-3.2.** Once a month a lasting notice offers the administrator to repeat the test with the
  recovery key, to prove that the key still opens the backups.
- **BKP-3.3.** A failed test gives a severe notice (`ORN_BKP_TEST_FAILED`).

## BKP-4 Outside copy of the seals

- **BKP-4.1.** On a single computer, the first start offers and recommends an outside copy of the
  audit seals. `ornis` does not read the audit: it configures the seals place of Accipiter through
  its published configuration (OPEN-10).
- **BKP-4.2.** The recommended choice is a public time-stamping service (RFC 3161), two of them,
  whose answers are verified against the seal. A folder on another disk or a cloud folder is
  offered as "a copy", not as independent proof, unless it is append-only storage.
- **BKP-4.3.** The head of the record of `ornis` (ADM-6.2) is stamped with the seals.
- **BKP-4.4.** If skipped, a lasting notice stays until it is turned on or marked "Not wanted";
  that choice is recorded.

## BKP-5 Restore and moving

- **BKP-5.1.** "Restore a backup" is offered at the first start of a new computer and in the
  console. It asks for the backup file, the recovery key, and the fingerprint of BKP-2.3, typed or
  scanned from the printable sheet. A signature that does not match the fingerprint is refused
  with `ORN_BKP_SIGNATURE_INVALID`; a wrong key with `ORN_BKP_KEY_WRONG`.
- **BKP-5.2.** A restore needs the confirmation of ACS-3.5. Before it, `ornis` writes "restore
  requested" with the instant restored to the outside copy of the seals and to its record, and keeps
  the current state as a read-only archive, never deleted by `ornis`. After it, the record of the
  restored installation receives "restored to instant X", and the record entries made after X are
  copied back from the archive. A gap between the outside seals and the restored audit is shown as
  a known restore, not as tampering, when it matches a recorded restore.
- **BKP-5.3.** A backup is restored with the row that made it (DLV-10.5), even if withdrawn, with no
  service open to persons until the installation is upgraded to a row not withdrawn (UPG-1.8).
- **BKP-5.4.** The assistant proposes the same address, so every passkey stays valid. A different
  address follows NET-1.4.
- **BKP-5.5.** Restoring over a running installation can be undone from the archive of BKP-5.2.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_BKP_INCOMPLETE` | BKP-1.6 | A part failed its check |
| `ORN_BKP_SPACE` | BKP-1.5, BKP-3.1 | Not enough room |
| `ORN_BKP_KEY_WRONG` | BKP-5.1 | The key does not open the backup |
| `ORN_BKP_SIGNATURE_INVALID` | BKP-5.1 | The manifest is not signed by the fingerprint given |
| `ORN_BKP_ROW_UNKNOWN` | BKP-5.3 | The backup names a row this `ornis` does not know |
| `ORN_BKP_TEST_FAILED` | BKP-3.3 | The weekly test failed |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Backup with every module of method `commands` running | No pause | BKP-1.4 |
| 2 | `age -d -i <recovery> backup.age \| tar -t` on each platform | Lists the manifest and parts | BKP-2.1 |
| 3 | A backup built with the public recipient by someone else | `ORN_BKP_SIGNATURE_INVALID` | BKP-2.3, BKP-5.1 |
| 4 | One module's `verify_backup` fails | Failed backup; severe notice | BKP-1.6 |
| 5 | Weekly test | No port, file or process of the running installation changes | BKP-3.1 |
| 6 | Folder with room for one backup | `ORN_BKP_SPACE` before writing | BKP-1.5 |
| 7 | Restore without a fresh sign-in | `ORN_ACS_CONFIRMATION_REQUIRED` | BKP-5.2 |
| 8 | Restore to yesterday | Outside seals show the recorded restore; archive kept; later record entries present | BKP-5.2 |
| 9 | Move to a new computer, same address | Every passkey works; same audit chain | BKP-5.4 |
| 10 | Restore on another platform | Same state | DLV-10.3 |
