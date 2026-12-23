# Installation and first start

## Purpose

This file states the three doors through which Ornis is installed, what every door has in
common, the two phases of an installation, what the installer checks, and the steps of the first
start up to the first sign-in of the first administrator. One program serves the three doors.

## Depends on

[`experience.md`](experience.md) (EXP), [`identity-provider.md`](identity-provider.md) (IDP),
[`access.md`](access.md) (ACS), [`addresses.md`](addresses.md) (NET),
[`backup.md`](backup.md) (BKP), [`processes.md`](processes.md) (PRC),
[`../delivery/contract.md`](../delivery/contract.md) (DLV-2, DLV-4),
[`../platform/compatibility-table.md`](../platform/compatibility-table.md) (CMP).

## INS-1 One program, three doors

- **INS-1.1.** The download page asks "What do you want it for?" and offers three doors:

| Door | Key | For | Started by |
|---|---|---|---|
| Trial | `trial` | Trying Ornis on one computer, for one person | One terminal line |
| Office | `system` | An office | The official installer of the system |
| Server | `containers` | A company server with a container engine | A standard Compose file |

- **INS-1.2.** The three doors install the same programs of the same row of the compatibility
  table (CMP-1). Only how processes are started changes (PRC-2).
- **INS-1.3.** Nothing is installed or started before its Sigstore signature, checksum and
  admission in the row are verified (DLV-4, DLV-14.10, CMP-3), offline. A failure stops the
  installation with `ORN_INS_UNVERIFIED` and names the file.
- **INS-1.4.** From trial to office, one assistant keeps data, model and history (PRI-8). It
  creates new secrets and a new local authority, and every person registers its passkey again
  (NET-1.4), because the trial address differs. Between office and server, the move is a backup
  and its restore (PRI-11, BKP-5).
- **INS-1.5.** For the doors `system` and `containers`, a complete offline package holds every file
  of the row and the trust material of DLV-14.10. Upgrades can be loaded from the console as a
  file (UPG-1.6).
- **INS-1.6.** Every door is tested on every release; a release whose door fails is not published
  (CMP-4).
- **INS-1.7.** **Platforms by door** [Maintainer, decision 34]: Windows and Linux have the
  office door from version 0.3.0 and the server door from version 0.4.0; the trial door comes in the
  first row that meets INS-2.2; macOS has the trial door, and the office door when
  a customer asks for it. Modules still deliver macOS under C6 (DLV-2.2).
- **INS-1.8.** `ornis` itself is released under DLV-4, with its own signer in CMP-6. The trial line
  downloads a small starter that verifies the bundle of `ornis` before running it; the download
  page shows the expected SHA-256. For every first download, the guide gives the one command that
  verifies its Sigstore bundle against the signer of CMP-6; SEC-4.7 states what holds without it.

## INS-2 Trial door

- **INS-2.1.** One terminal line downloads and starts `ornis` in the foreground, without
  administrator rights, for the current user only, while the terminal stays open. `ornis` starts
  the services itself (PRC-2.3).
- **INS-2.2.** It listens only on the loopback interface, at `http://localhost` with the ports of
  NET-4.2 for the trial. `localhost` is a secure context for browsers, so passkeys work without a
  certificate and nothing is added to any trust store. Browsers share cookies between the ports of
  one host, so every service uses its own cookie names. A module refuses an `http` address today
  (DLV-12.2): the trial door ships in the first row whose every module accepts `http://localhost`
  for its own address and its issuer while it listens only on loopback (OPEN-15).
- **INS-2.3.** Every screen shows the fixed banner "Trial mode".
- **INS-2.4.** The trial uses the bundled provider and the first start of INS-6, without the steps
  of other devices (NET-2.4) and of the backup folder.

## INS-3 Office door

- **INS-3.1.** One installer per system, in the official format: MSI on Windows, PKG on macOS, DEB
  and RPM on Linux (TEC-1).
- **INS-3.2.** **Two phases.** Phase 1 is the package, run with the administrator rights of the
  computer: the checks of INS-5 that need no answer, the files, one account per service, the
  service registration (PRC-2), and the updater (PRC-5). The package manager undoes phase 1.
  Phase 2 is the first start (INS-6), in the browser, without those rights; undoing it never
  removes the package.
- **INS-3.3.** At the end of phase 1 the installer opens the first-start link (INS-6.2) in the
  browser of that computer, through a file that only that person can read and that is deleted when
  the link is used, in a folder of that person that is not hidden, since some browsers
  cannot read hidden ones; the installer also shows the command `ornis first-start-link` in case
  the page does not open. The arguments of a process are not used, because other users of the computer can read the arguments of a process. On a
  computer without a desktop, it prints the link to the terminal that ran the installer, and never
  to a log, with the one SSH line that brings the loopback port of INS-6.7 to the person's own
  computer.
- **INS-3.4.** An answers file, with the keys of CFG-2, lets an administrator install without
  questions; the first administrator still uses the link.
- **INS-3.5.** Without administrator rights, the installer offers an installation inside the
  user's own account, with the same programs (PRI-7), and states its limits: services stop when
  the user signs out; any program run by that user, and each module, can read its secrets; it serves only this
  computer, never other devices or the internet (NET-5). Passing to the office door is an
  assistant that creates new secrets and a new authority (INS-1.4).
- **INS-3.6.** No operating-system signature is ever paid for (CIN-2.6). Where a file is unsigned,
  the guide states the exact warning and steps of each system, and INS-5.1 reads whether Smart App
  Control is on in Windows 11 and states its effect.
- **INS-3.7.** On macOS, trusting the local authority needs the person's system password in its
  own session; the first start asks for it as one step.
- **INS-3.8.** **Before version 0.4.0**, which brings the upgrades of UPG, a later version is
  installed by running its installer over the present one. The installer refuses an earlier version,
  and goes on only after a good backup (BKP-1.6) with the services held (PRC-7.3); if a service does
  not answer its probe afterwards, it returns to the programs and the state of before.
- **INS-3.9.** **From version 0.4.0**, the updater and the package of the system never overwrite each other. Going from 0.3 to 0.4.0 follows
  INS-3.8. Over an installation, a package changes no program by itself: a later one hands its row to the updater as a loaded
  file (UPG-1.16); an earlier one is refused; an equal one, or a repair, only puts back missing files of the row that the
  updater recorded. Removing the package removes every program that the updater installed.

## INS-4 Server door

- **INS-4.1.** One Compose file starts each module in its own container from the image the module
  publishes (DLV-2.5). Every image is referenced by `files[].image_digest`, never by a tag. Online,
  `ornis` verifies the `.oci.tar` and loads it into the engine; it never pulls by tag. `ornis` never
  rebuilds an image (PRI-1).
- **INS-4.2.** Supported engines: Podman and Docker Engine, rootful and rootless, with `podman
  compose` or `docker compose`. The guide names Podman first, because it is free for every use
  and runs without administrator rights [Maintainer, decision 38]. On Docker Desktop, `ornis`
  works and shows the warning "Docker Desktop is meant for testing, and its licence may have a
  cost for your organization. For daily use, use the official installer or a Linux server."
  Containers listen on high ports; the ports of NET-4.2 are published
  mappings, on the internal addresses of NET-5.4 only. Volumes carry SELinux labels.
- **INS-4.3.** `ornis` runs on the host, not in a container, installed by the package of INS-3, and
  controls the engine to pause, back up and upgrade. Control of a rootful engine is equal to
  administrator rights on the host; rootless Podman is recommended, and SEC-4 states the risk.
- **INS-4.4.** Each secret is mounted only into the container of its service, as a file of mode
  `0400` owned by `files[].user`. Configuration and state are the files and places of DLV-6 and
  DLV-9.
- **INS-4.5.** The server door uses an own domain or DNS records, never mDNS (NET-2.1).
- **INS-4.6.** On a server without a desktop, `ornis first-start-link` prints the link to the
  terminal of the administrator who runs it, never to a log.

## INS-5 Checks

- **INS-5.1.** Before it changes anything, phase 1 checks, and states each failure with the exact
  step that fixes it (EXP-1.3): free space against INS-7; the version of the operating system
  against DLV-2.3; the ports of NET-4.2 and NET-4.5, including Windows HTTP.sys reservations, naming
  the program or the Windows service that holds a port; Smart App Control on Windows 11.
- **INS-5.2.** In phase 2, once the address is prepared (INS-6.1 step 4), except the folder, checked
  when it is chosen: that the address and every service name
  resolve on this computer to its own address; that the local firewall lets the network reach
  them, when other devices use the installation; that the backup folder is on another disk; that
  the system disk is encrypted, otherwise a recommendation. When other devices use the
  installation, also: on Windows, that the network is private or of a domain, with the button that
  opens the page of Windows where the person changes it, since `ornis` never changes it itself; and,
  as a recommendation, that the computer does not sleep while it is plugged in.
- **INS-5.5.** **Another device arrives.** When other devices use the installation, the first start
  ends with one real proof: it shows the QR code of NET-2.4 and asks to open it on a phone or on
  another computer. `ornis` sees the request arrive from another address and says "Your device
  reached Ornis". If none arrived in 2 minutes it states the causes in order, each with its step:
  another Wi-Fi network, a VPN on the device, a network that keeps devices apart, the assistant of
  NET-2.6. After the arrival, the console shows the guide of the system of that device (NET-2.4), so that
  its certificate is also installed. The person can go on without it; a lasting notice stays until a device arrives.
- **INS-5.6.** A port that another program takes after the installation gives a severe notice that
  names it, instead of a service that only does not start.
- **INS-5.3.** A check that is a recommendation never blocks the installation.
- **INS-5.4.** On a system older than every reference system of its platform that its maker no
  longer fixes (Windows 10, macOS 13), the installer goes on with the warning "This system no
  longer receives security fixes. We recommend updating it." No version is tested there and no
  result is promised [Maintainer, decision 37].

## INS-6 First start

- **INS-6.1.** The first start takes 15 minutes or less (EXP-2.1) and has these steps, in order:
  1. language, detected from the system and changeable; then "New installation" (selected) or
     "Restore a backup", which follows BKP-5.7 instead of the steps below;
  2. the name of the organization, from which the address is proposed (NET-2.1), then "Will Ornis
     be used only on this computer, or also from other devices?" (default: only this
     computer), and, for other devices, "Does your organization have its own domain?" (NET-1.2);
  3. the checks that need no address: the network, its category and sleep (INS-5.2);
  4. the preparation of the address: authority, trust and firewall (PRC-5.2, INS-6.7), on macOS
     the trust of INS-3.7, and then the other checks of INS-5.2;
  5. the identity question of INS-6.4;
  6. the first administrator (INS-6.5);
  7. backups: the folder, then the recovery key (BKP-2.2), which seals the root key (NET-2.9);
  8. offers already selected: the outside copy of the seals (BKP-4) and, from the version that has
     UPG-3, night-time security fixes;
  9. when other devices use the installation, the proof of INS-5.5;
  10. a summary with the address to sign in.
- **INS-6.2.** **First-start link.** Phase 1 creates a one-time link (IDP-8) valid for 60 minutes
  [Default]. The first opening uses it and starts a session bound to that browser, which every
  step of the first start requires and which ends with INS-6.5; without it, the console answers only
  a page that says how to get the link. When it expires, `ornis first-start-link`, run by an
  administrator of the computer, creates a new one and voids the old one and its
  session. On a computer with a desktop, the applications menu has the entry "Continue setting up
  Ornis" until the first start ends: it asks for an administrator of the computer in the dialog of the system,
  does the same and opens the browser, with no terminal (EXP-1.2) and under INS-3.3.
- **INS-6.3.** Every step has "Next", a recommended answer selected, "Back", and visible progress
  with the time left (EXP-1.4). The first step has no "Back". The count starts at 10
  and goes down when an answer makes a step unnecessary; it goes up only when the person goes back and changes that answer. An unmet check changes nothing and stays on its
  step. A failure while `ornis` changes something undoes the steps of phase 2 before it,
  including any account created in the bundled provider, and keeps the package. In both cases, what the
  person typed is kept, except a secret.
- **INS-6.4.** **Identity question.** The text, in the catalog of both languages, is:
  - Question: "Does your organization already have an identity provider (single sign-on)?"
  - Help: "Choose "Yes" if your team already signs in with a company account, such as the
    work e-mail account. Ornis will connect to it through OpenID Connect."
  - Options: "Yes, connect the organization's identity provider" and "No, use the identity
    provider included in Ornis (recommended if you are not sure)", selected.
  The Spanish text is the one approved by the maintainer (decision 13). With "Yes", the assistant
  follows IDP-2 and IDP-7.2, then asks which group maps to each role (ACS-2.3).
- **INS-6.5.** **First administrator.** The person holding the first-start link registers its
  passkey (bundled provider) or signs in (company provider, ACS-5.2) and becomes the first
  administrator, recorded by (issuer, subject). With the bundled provider the console first asks its
  name, and says which place to choose when the system asks where to keep the passkey: this computer on
  Windows, the password manager of the phone on Android. A passkey that was not created
  gives `error.passkey-not-created` and the step stays. The session of INS-6.2 then goes on as that person.
- **INS-6.6.** The summary of step 10 recommends a second passkey, with a
  lasting notice until done or marked "Not wanted". It is registered on another device that already trusts the
  certificate (NET-2.4) or, from this computer, on a phone through the code that the browser itself shows
  [To verify on a real phone, before its implementation].
- **INS-6.7.** **Before the certificate exists**, `ornis` serves the first start on loopback only,
  over HTTP on the console's port of the trial (NET-4.2); no other computer can reach it. After step
  4 it opens the console's HTTPS name by itself, handing over the session with a one-time link
  (IDP-8), and closes that port. When "Back" or a failure undoes step 4, `ornis` opens the
  loopback port again and hands the session back the same way before it removes anything. A person who follows through SSH first trusts the root on its own
  computer, as NET-2.4 states.

## INS-7 Computer requirements

- **INS-7.1.** Targets [Maintainer, decision 27], which become commitments only once the joint test
  measures them (PRF): a person's own computer also used for other work, 8 GB of memory, for one
  person; a computer dedicated to Ornis, 4 GB, for a small office; in both, 20 GB free plus the
  space of the data.
- **INS-7.2.** `ornis` limits the memory of each service where the system allows it (PRC-6).
- **INS-7.3.** The installer warns on memory; it never refuses on memory alone.
- **INS-7.4.** Each release publishes a measured table of the people and data each size holds.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_INS_UNVERIFIED` | INS-1.3 | A file failed its signature, checksum or admission |
| `ORN_INS_SPACE` | INS-5.1 | Not enough free space |
| `ORN_INS_SYSTEM_VERSION` | INS-5.1 | Operating system older than the reference |
| `ORN_INS_PORT_IN_USE` | INS-5.1, INS-5.6 | A port of NET-4.2 is taken |
| `ORN_INS_NAME_UNRESOLVED` | INS-5.2 | A name does not resolve to this computer |
| `ORN_INS_LINK_REQUIRED` | INS-6.2 | A first-start step without its link |
| `ORN_INS_NETWORK_PUBLIC` | INS-5.2 | The network of Windows is public, so no other device arrives |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | One archive of the row with a wrong signature | `ORN_INS_UNVERIFIED`; nothing installed | INS-1.3 |
| 2 | Same row through the three doors | Same program files, byte for byte | INS-1.2 |
| 3 | Trial door | Loopback only; `localhost`; no trust store changed; banner on every screen | INS-2.2, INS-2.3 |
| 4 | Office door without administrator rights | User-account installation with its limits; other devices refused | INS-3.5 |
| 5 | A first-start step requested from another device without the link | `ORN_INS_LINK_REQUIRED` | INS-6.2 |
| 6 | Step 7 fails | Steps 1 to 6 undone, provider account included; package kept | INS-6.3 |
| 7 | First-start link used twice | Second use refused | INS-6.2, IDP-8.2 |
| 8 | Headless Linux | Link printed to the installer's terminal; absent from journald and every log | INS-3.3 |
| 9 | Compose file under Docker, rootful and rootless Podman | Every service starts; images by digest | INS-4.1, INS-4.2 |
| 10 | Registry tag moved to another image | The moved image never runs | INS-4.1 |
| 11 | Each container reads every secret file | Only its own | INS-4.4 |
| 12 | Answers file with every key | No question but the first administrator | INS-3.4 |
| 13 | Trial promoted to office | New secrets and authority; history kept; passkeys re-registered | INS-1.4 |
| 14 | Port 80 or 443 held by a Windows service, before and after the installation | `ORN_INS_PORT_IN_USE` with its name; afterwards, a severe notice | INS-5.1, INS-5.6 |
| 15 | Windows on a public network, other devices wanted | `ORN_INS_NETWORK_PUBLIC` with the button; the category is not changed by `ornis` | INS-5.2 |
| 16 | A phone opens the QR code | "Your device reached Ornis" | INS-5.5 |
| 17 | No device opens it in 2 minutes, and the person goes on | The causes in order; lasting notice until one arrives | INS-5.5 |
| 17b | "Only this computer", then back and "other devices" | The count goes from 10 to 8, and again to 10 | INS-6.3 |
| 18 | Every port scanned from another computer during steps 1 to 4 | None answers | INS-6.7 |
| 19 | First-start link opened in a second browser | `ORN_IDP_LINK_USED`; the first goes on | INS-6.2 |
| 20 | `ornis first-start-link` during a first start | New link; the session of the old one ends | INS-6.2 |
| 20b | The menu entry with an expired link, as an administrator of the computer and as another person | The first start goes on without a terminal; refused | INS-6.2 |
| 20c | Step 3 finds a public network, and it is corrected | Same step, nothing undone, answers kept | INS-6.3 |
| 21 | Another user of the computer lists processes and files while the link opens | The link is not readable | INS-3.3 |
| 22 | First start of a computer without a desktop, through SSH | Completed; no HTTP answered outside loopback | INS-3.3, INS-6.7 |
| 23 | System disk without encryption | Recommendation shown; installation goes on | INS-5.2, INS-5.3 |
| 24 | Trial door: cookies of every service | No two with the same name | INS-2.2 |
| 25 | "Back" from step 5 to step 2, and another name | The first start goes on without a warning; the first root is no longer trusted | INS-6.3, INS-6.7 |
| 26 | A later installer over an installation in use; the same with a service that does not answer afterwards; an earlier installer | Nothing lost; programs and state of before back; refused | INS-3.8 |
| 26b | Upgraded by the console; then a repair, the old package, a later one, and its removal, on each system | Same row; refused; upgraded with its backup; nothing left | INS-3.9 |
