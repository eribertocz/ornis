# Threat model

## Purpose

This file states what `ornis` protects, from whom, and which rule answers each threat. Every
threat has a rule; a threat without one is a specification defect.

## Depends on

Every file of [`../behavior/`](../behavior/), [`../delivery/contract.md`](../delivery/contract.md)
(DLV-4).

## SEC-1 Assets

| Asset | Where |
|---|---|
| Business data and results | Modules only; `ornis` copies module state as opaque files and never parses it (PRI-2, BKP-1.3) |
| Identities and passkeys | Identity provider |
| Roles | Modules' configuration, written by `ornis` (ACS-1.2) |
| Audit chain and seals | Accipiter; outside copy (BKP-4) |
| Secrets (keys, client secrets, authority key) | Secret places (SEC-2) |
| Backups | Backup folder, encrypted (BKP-2) |
| The programs installed | Release files, signed (DLV-4) |

## SEC-2 Secrets

- **SEC-2.1.** Every secret is created at installation, unique to it (PRI-5), and written only in
  the secret places that DLV-6.4 declares, readable only by the account of the service that uses
  it and by the backup helper (PRC-5.6).
- **SEC-2.2.** No secret is written in a log, an error, a notice, the record of `ornis`, a
  diagnostic report or an address (PRI-6).
- **SEC-2.3.** Secrets travel into backups only encrypted (BKP-2).

## SEC-3 Threats and answers

| # | Threat | Answer |
|---|---|---|
| T1 | A forged or altered module release | The first download is trusted as SEC-4.7 states. Signature, checksum, signer and admission verified offline (INS-1.3, DLV-14.12) |
| T2 | A known vulnerable component in a row | Bills of materials compared; row withdrawn (CMP-5) |
| T3 | Factory password guessed | None exists (PRI-5) |
| T4 | A person on the network drives the first start | Every step needs the first-start link (INS-6.2) |
| T5 | One-time link stolen or guessed | 128 bits, fragment only, single use, rate limited, short life (IDP-8); handed to the browser through a private file (INS-3.3) |
| T6 | Unattended session names an administrator | Fresh sign-in with `auth_time` (ACS-3.5) |
| T7 | Rogue administrator | Changes recorded in a chained, stamped record and sent to every administrator, by mail too (ACS-3.7, ADM-6); no one acts as another unseen (ACS-6.5) |
| T8 | Installation left without administrator | Never zero (ACS-3.1); rescue (ADM-5.3) |
| T9 | Removed person keeps access | Sessions and refresh tokens revoked, short tokens, introspection; bound stated (ACS-4); a restore never returns access (BKP-5.6) |
| T10 | Company groups leak into Ornis, or a self-made group | Only mapped groups, by identifier (ACS-1.6, ACS-2.3) |
| T11 | Identity taken over through a change of provider | Verified mail, pending joins confirmed by an administrator (IDP-6.1) |
| T12 | Issuer mix-up or a malicious discovery address | Issuer byte-equal; `https` only; loopback refused (IDP-2) |
| T13 | Local authority used to impersonate other sites | Two levels; name constraints; root key sealed to the recovery key (NET-2.3, NET-2.9) |
| T14 | A false authority offered to devices, or the root changed on its way over HTTP | Fingerprint compared on each device with the console; warnings never accepted; one file and nothing else over HTTP (NET-2.4, NET-4.5) |
| T15 | mDNS name squatted | No silent rename; severe notice (NET-2.2); a false server has no certificate of the installation's authority, and HTTPS only (NET-2.3, NET-4.5) |
| T16 | Traffic read on the network | HTTPS only (NET-4.5) |
| T17 | One service attacks another in the browser | Own names, `__Host-` cookies, strict policies (NET-4.6); origin, host and session token checked by the console (ADM-1.4) |
| T18 | Exposure to the internet by accident | Internal ranges enforced; separate confirmed choice; no public range; one internal address in the server door (NET-5) |
| T19 | Backup stolen | Encrypted; recovery key stored nowhere (BKP-2.2) |
| T20 | Forged backup restored | Signed manifest checked against the printed fingerprint (BKP-2.3, BKP-5.1) |
| T21 | Audit erased by a restore | Restore confirmed, recorded outside first, previous state archived (BKP-5.2) |
| T22 | Backup silently broken | Verified parts; weekly test (BKP-1.6, BKP-3) |
| T23 | Audit erased on a single computer | Outside copy of the seals, time-stamped (BKP-4) |
| T24 | Rescue abused from the network | Loopback listener, host administrator only, 15 minutes, recorded and notified (ADM-5.3) |
| T25 | Data sent out without consent | Closed list of connections (CFG-3) |
| T26 | Another user of the computer reads secrets | One account per service; explicit permissions (PRC-5.4) |
| T27 | `ornis` compromised | Unprivileged; cannot write programs (PRC-5.1); the updater verifies its own copy (PRC-5.5); keys behind helpers (PRC-5.3); changes it writes are recorded by the modules where they publish it. It cannot uninstall (PRC-5.2). What it can still do is SEC-4.12 |
| T28 | Downgrade or freeze through an old table or row | Only later rows; highest table kept by `ornis` and by the updater (UPG-1.1, UPG-2.2, PRC-5.5). The only ways back are the row the updater recorded and the row of a verified backup (PRC-5.2). Freeze: SEC-4.8 |
| T29 | Stale Sigstore trust | TUF metadata carried with every release (DLV-14.10) |
| T30 | Image swapped in a registry or in the engine | No registry; the digest is read from the engine after loading (INS-4.1, INS-4.8) |
| T31 | Decompression bomb in a release | Limits (DLV-14.11) |
| T32 | Disk of the computer stolen | Recommendation of disk encryption at the first start (INS-5.2) |
| T33 | Wrong system clock | Notice when the clock moves; monotonic lifetimes (PRC-4.4) |
| T34 | Trial or user-account secrets carried into production | New secrets and authority on promotion (INS-1.4) |
| T35 | Suspected compromise of a key | Key rotation (SEC-5) |
| T36 | A module plants a link or a crafted file to read secrets through a backup | Backup helper follows no link and parses nothing; module commands run as the module (PRC-1.1, PRC-5.6) |
| T37 | Data lost by a power cut or a full disk | Journal, hold and disk rules (PRC-7, PRC-8) |
| T38 | A stolen phone or key | One passkey removed (ACS-6.4) |
| T39 | A person deceived into approving the sign-in of someone else | No sign-in from another device and no device code flow (IDP-4.7, IDP-7.4) |
| T40 | The administration of the bundled provider taken by the first visitor, or by an assistant that acts for a person | Its first page never opens; no person holds it (IDP-4.9, IDP-4.10) |
| T41 | A release published again under the same version after its admission | The row holds the digest of each release sheet (CMP-1.5) |
| T42 | A module taken over after its installation | Its own account and limits (PRC-5.4, PRC-6); a token with only the scopes that its client asks for (ACS-1.11); an administrator stops the service or pauses Ornis (PRC-3) |
| T43 | `ornis` taken over deletes the installation | The updater accepts "uninstall" only from an administrator of the computer (PRC-5.2) |
| T44 | `ornis` taken over replaces the recovery key with one of its own and reads the next backups | The backup helper asks for the key in use, or for an administrator of the computer (BKP-2.11) |

## SEC-4 Accepted risks and out of scope

- **SEC-4.1.** The security of the company identity provider, the customer's network, routers and
  devices. The guides state what the customer must do.
- **SEC-4.2.** A person with administrator rights on the installation's computer can do anything
  there; the rescue (ADM-5.3) relies on it on purpose.
- **SEC-4.3.** In the server door, the engine helper controls the engine: with a rootful one, that equals administrator
  rights on the host. `ornis` does not (INS-4.7), so a compromised `ornis` only reaches the closed operations of the helper.
- **SEC-4.4.** A legitimately signed release of a module whose maintainer was compromised. Rows are
  admitted only after the joint test, which reduces but does not remove this risk.
- **SEC-4.5.** An offline installation learns of a withdrawn row only when a new file is loaded.
- **SEC-4.6.** Unsigned programs on Windows and macOS: people see the system's warning and the guide
  gives the steps (CIN-2.6) [Maintainer, decision 30].
- **SEC-4.7.** The first program of `ornis` a person downloads runs before `ornis` can verify
  anything: it is trusted through the HTTPS of the download page, unless the person runs the
  verification command of the guide (INS-1.8).
- **SEC-4.8.** Whoever controls the download server can keep showing the last genuine table: `ornis`
  sees no later row and no error. An old genuine installer is accepted until a check receives a later table (UPG-2.2).
- **SEC-4.9.** With one administrator only, or without the outside copy of the seals, the record of
  what that administrator did is a local record that an administrator of the computer can remove.
- **SEC-4.11.** Whoever controls `ornis`, or is an administrator of the bundled provider, can give any
  person any role. ACS-1.10 finds it within a day; it does not prevent it.
- **SEC-4.12.** **What whoever controls `ornis` can still do**, within the closed operations: stop the services of the modules, change their configuration, their issuer and their secrets, open the installation to the
  internet, delete the backups that `ornis` writes, make a new local authority that this computer and its modules trust (PRC-5.3), and write its own record again with a chain that is right. The proof against it
  is outside: the stamps and the outside copy of the seals (BKP-4), a second copy of the backups on a disk that the computer does not keep connected, and the logs of the updater and of the helpers, which `ornis` cannot write.
- **SEC-4.13.** **In the office door, a module may open connections to any address, and another port.** Mergus and Accipiter read the sources of the customer, and `ornis` does not know which they are, so it closes none (the server door does, NET-5.5). A port that `ornis` did not give is
  outside NET-5.9: only the firewall of the computer, on by default on Windows, closes it. A customer that needs it closes them in
  its own firewall, and the guide says which ones `ornis` itself uses (CFG-3).
- **SEC-4.10.** In the trial door, every service and every other program served on `localhost`
  receives the cookies of the others, because browsers do not separate them by port. The trial is
  for one person and invented or copied data; its page says so.

## SEC-5 Key rotation

- **SEC-5.1.** "Rotate keys" creates new values, confirmed (ACS-3.5), for: the intermediate of the
  local authority (and, by choice, the root, which re-trusts every device), the client secrets of
  every client, the signing key of the bundled provider, the credential `ornis` uses on it, the secrets
  generated for each module (DLV-6.7) where the module accepts a new one, the backup signing key and
  the installation key of backups (BKP-2.6), and the DNS permission (with the guide). The recovery key has BKP-2.5.
- **SEC-5.3.** **One action.** "Rotate keys" changes all of them at once: the person does not choose among keys. The page offers two things apart, never selected
  beforehand: the certificate of the devices (the root), with what every device must then do, and the recovery key (BKP-2.5). Before the start it states
  the pause (EXP-2.3) and that every person signs in again. The rotation ends every session, because a copied key may have made one. An interrupted rotation ends, after the start
  of PRC-7.2, with every key new or every key as before, never with two parts that do not know each other; an old value is deleted only when its new one works.
- **SEC-5.4.** **The order of "Rotate keys".** With a local authority, the page says beforehand that the sheet is needed, because a new intermediate asks for the recovery key (NET-2.9): another key is `ORN_BKP_KEY_WRONG` and nothing changes, and
  "I have lost the key" goes to BKP-2.5, which makes a new authority too. Then, with the modules stopped:
  1. what can be undone: the DNS permission when the person gives a new one, the authority with its leaves, and the client secrets, added in the provider beside the earlier ones. Each is tried. Whoever holds a key keeps
     the one before, for this task alone, and brings it back or forgets it when the task asks, never saying its value (PRC-5.2, operation 7; PRC-5.3). A cut or a failure here undoes the task;
  2. the signing key of the bundled provider, whose program replaces it with the provider stopped and has no way back. After a cut or a failure in this step, the provider starts for this computer only: while its public
     keys are those of before, nothing changed and the task is undone. Otherwise the task is only finished, at the next start and, without a restart, every minute (`task.unfinished.*`);
  3. every session ended, the keys of the backups (BKP-2.6), the earlier values forgotten, and the services open.

  The outcome names, never as a failure, what only a person can change: the DNS permission when no new one was given, and the client secrets of a company provider or of a bridge.
- **SEC-5.2.** Every rotation is recorded and the guide holds the steps for a suspected compromise.

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Search every file of an installation for secret patterns | None outside the secret places | SEC-2.1 |
| 2 | Logs, record and report after a full test run | No secret, no token, no value | SEC-2.2 |
| 3 | Each row of SEC-3 | Its named rule has a test | SEC-3 |
| 4 | Rotate keys, then sign in, query and restore | Everything works with the new keys; old ones refused, except to read the backups of their time (BKP-2.6) | SEC-5.1 |
| 5 | Rotate keys with a session open in another browser; `ornis` ended by force after each step | That session is refused; all new or all as before, and everything works | SEC-5.3 |
| 5b | The command of the provider fails before it changes its key, after it, and with the provider unable to start | Undone, and the services open; finished; tried every minute, and finished once it starts | SEC-5.4 |
| 5c | "Rotate keys" with the key of another installation; with a company provider and an own domain, without a new DNS permission | `ORN_BKP_KEY_WRONG`, nothing changed; done, naming the two that a person has to change | SEC-5.4 |
| 5d | `ornis` asks the updater or the issuing helper to bring back an earlier key without that task, or after its end | Nothing comes back, and the key in use stays | SEC-5.4 |
