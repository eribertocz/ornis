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
  (NET-1.4), because the trial address differs.
- **INS-1.11.** Between the office door and the server door, the move is a backup and its restore (PRI-11, BKP-5, BKP-5.8).
- **INS-1.5.** For the doors `system` and `containers`, the package of the row (INS-1.10) holds every file
  of the row and the trust material of DLV-14.10. Upgrades can be loaded from the console as a
  file (UPG-1.6).
- **INS-1.10.** **The package of a row** is one file for each door and platform, `ornis-<version>-row-<door>-<platform>.tar`, with `<door>`
  `system` or `containers`. The same file serves to install without a network, to upgrade by download and to be loaded by a person. It is an
  uncompressed tar, attached to the release and signed as DLV-4.2, that holds regular files only:
  1. `row.json` and its `row.json.sigstore.json`, so that a person loads one file and nothing else;
  2. `ornis/`, `provider/` and one folder for each module: every file with its published name, beside its `.sigstore.json`, with the release sheet
     and the checksums of its release; for the provider, its program alone, which the table verifies (IDP-4.3). `ornis/` also has the compatibility table;
  3. `trust/`, the chain of UPG-2.5.

  `row.json` is `{"package":1,"ornis":"<version>","door":"<door>","platform":"<platform>","part":1,"parts":1,"files":[{"path":"<path>","bytes":<n>,"sha256":"<sha256>"}]}`,
  with every other file, in the order of the tar, which is that of the bytes of the paths. A link, a file that `row.json` does not
  name, one missing or one with other bytes is `ORN_INS_UNVERIFIED` in an installation and `ORN_UPG_UNVERIFIED` in an upgrade.
- **INS-1.12.** **A package that is too large.** GitHub accepts files under 2 GiB, 1 000 in each release, with no limit of the whole [Verified: GitHub documentation,
  2026-12-23]. A package that would pass 1 900 000 000 bytes is made of parts, the second named `ornis-<version>-row-<door>-<platform>-2.tar`, and
  so on. Each part is a package with its own `row.json` and whole files, and `parts` says how many there are. Nothing changes until every part is there; those
  missing are named. A file of a module that does not fit in one part stops the release.
- **INS-1.13.** **The installer of the system** holds the programs of `ornis` and takes the rest from the package of its row that is in its own
  folder. When there is none, it downloads it (CFG-3).
- **INS-1.6.** Every door is tested on every release; a release whose door fails is not published
  (CMP-4).
- **INS-1.7.** **Platforms by door** [Maintainer, decision 34]: Windows and Linux have the
  office door from version 0.3.0; Linux has the server door from version 0.4.0 (INS-4.2); the trial door comes in the
  first row that meets INS-2.2; macOS has the trial door, and the office door when
  a customer asks for it. Modules still deliver macOS under C6 (DLV-2.2).
- **INS-1.8.** `ornis` itself is released under DLV-4, with its own signer in CMP-6. The trial line
  downloads a small starter that verifies the bundle of `ornis` before running it; the download
  page shows the expected SHA-256. For every first download, the guide gives the one command that
  verifies its Sigstore bundle against the signer of CMP-6; SEC-4.7 states what holds without it.
- **INS-1.9.** A door is offered on a platform only when the row lists that platform (`rows[].platforms`), which means that every
  release of the row has it and CMP-4 passed there. Elsewhere phase 1 ends with `ORN_INS_PLATFORM_UNSUPPORTED` before any change. An
  image of another architecture is never started, not even by emulation.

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
  Control is on in Windows 11 and states its effect, with `check.smart-app-control` of `texts.md`. It is a recommendation (INS-5.3): when Windows cannot
  say it, nothing is stated.
- **INS-3.7.** On macOS, trusting the local authority needs the person's system password in its
  own session; the first start asks for it as one step.
- **INS-3.8.** **Before version 0.4.0**, which brings the upgrades of UPG, a later version is
  installed by running its installer over the present one. The installer refuses an earlier version,
  and goes on only after a good backup (BKP-1.6) with the services held (PRC-7.3); if a service does
  not answer its probe afterwards, it returns to the programs and the state of before.
- **INS-3.9.** **From version 0.4.0**, the updater and the package of the system never overwrite each other. Going from 0.3 to 0.4.0 follows
  INS-3.8. Over an installation, a package changes no program by itself: a later one leaves its row in the staging folder and
  asks `ornis` to upgrade, as an administrator of the computer; it waits and shows the outcome. When `ornis` does not answer in 60 seconds [Default], it changes
  nothing: `ORN_INS_ORNIS_ABSENT`, which names the rescue. An earlier one is refused; an equal one, or a repair, only puts back missing files of the row that the
  updater recorded. Removing the package removes every program that the updater installed.

## INS-4 Server door

- **INS-4.1.** One Compose file starts each module in its own container from the image the module
  publishes (DLV-2.5). Every image is referenced by `files[].image_digest`, never by a tag. It is loaded only from the
  verified `.oci.tar` (INS-4.8); no registry is ever contacted. `ornis` never
  rebuilds an image (PRI-1).
- **INS-4.2.** Supported engines, on Linux only: Podman 5.4 or later and Docker Engine 29 or later [Default], rootful and
  rootless, with `podman compose` or `docker compose` and cgroup v2. The guide names Podman first, because it is free for every use
  and runs without administrator rights [Maintainer, decision 38], and says which systems have a version of it that serves: Debian 13 has 5.4.2, but
  Ubuntu 24.04 has 4.9.3 [Verified: package lists of both, 2026-12-23], so there it names Docker Engine. Phase 1 states no engine, an older one, Docker
  Desktop, a missing Compose provider, cgroup v1, missing subordinate identifiers or the image store of INS-4.8 as `ORN_INS_ENGINE_UNSUPPORTED`, with the step that corrects
  each, and changes nothing. `ornis` never installs nor upgrades the engine: at every start its version is read again, and one
  that is not supported gives a severe notice, with no service changed.
  Containers listen on high ports; the ports of NET-4.2 are published
  mappings, on the internal addresses of NET-5.4 only.
- **INS-4.3.** `ornis` runs on the host, not in a container, installed by the package of INS-3, and
  never calls the engine: it asks the engine helper (INS-4.7) to pause, back up and upgrade.
- **INS-4.4.** Each secret is in the folder mounted only into the container of its service (INS-4.11), as a file of mode
  `0400` owned by `files[].user`. Configuration and state are the files and places of DLV-6 and
  DLV-9.
- **INS-4.7.** **Who holds the engine.** Control of an engine is control of everything that its account can touch, secrets included, even
  rootless. So one privileged program, `ornis-engine-helper` (ARC-1.1), is the only one that calls it. `ornis` has no access to its
  socket and belongs to no group that has it, and no container mounts it. The helper has these operations and refuses any other:
  1. read the kind, the version and the settings of the engine, and check that it can publish the ports of the installation;
  2. load the images of the row that the updater installed, and remove those of a row that is neither the installed one nor the previous one;
  3. prepare the containers, the networks and the names (NET-5.5) of the installed row;
  4. start, stop or remove one service, given its name, on the addresses that the updater recorded;
  5. start the provider for a preparation (INS-4.15);
  6. send one service the reload signal of its `tls_reload` (INS-4.11);
  7. run one declared command of a module (PRC-1.5);
  8. start and end the page of a pause (NET-4.7);
  9. read the state, the digest and the logs of those containers.

  It builds the Compose file by itself from the release sheets that the
  updater verified, and never takes from `ornis` a path, an image, a command or an option. With a rootless engine, phase 1 creates one
  account without sign-in that owns only this engine, with its own subordinate identifiers and with lingering on.
- **INS-4.8.** **The digest decides.** After loading an image, the engine helper reads its digest from the engine and compares it with
  `files[].image_digest`; a difference is `ORN_INS_UNVERIFIED`. The Compose file states `pull_policy: never`. Docker Engine needs its containerd image
  store, because the classic one does not load an OCI layout [Verified: test with Docker 29.9.3, 2026-12-23]. That Podman gives the same digest
  after loading, and starts an image by it without a name, is proved in the first commit of its implementation [To verify].
- **INS-4.9.** **Hardening of every container:** read-only root; every capability dropped; `no-new-privileges`; the default seccomp profile of
  the engine; the user `files[].user`; a limit of memory (PRC-6) and one of 512 processes [Default]; a temporary folder in memory of at most 64 MiB [Default]; never
  privileged, with a namespace of the host or with a device. Services share a network only with those that their `peers` or their issuer
  name. The logs have the limit of PRC-8.1. A module that cannot start like this does not enter a row (CMP-3).
- **INS-4.10.** The Compose file is generated and is passed by name, so that no other file is merged with it. A change that a person makes in it
  is not kept, and a notice says so.
- **INS-4.11.** **Secrets and certificates** are mounted as the folder of their service, read-only, never file by file: a mounted file keeps its
  old content when it is replaced by renaming [Verified: test on Linux, 2026-12-23]. The owner of each file on the host is the identifier that the engine maps to
  `files[].user`. After a certificate changes, `tls_reload` is applied through the engine and `ornis` checks that the service presents the new one.
- **INS-4.12.** **State.** Every place of `state[]` is a folder of the host inside the state folder of the installation, never a volume of the engine, so that no
  cleaning command of the engine deletes it. It has the private SELinux label. A place that another module reads (DLV-6) has the shared label
  and is mounted read-only in the reader. A restore gives each file its owner and label again.
- **INS-4.13.** A tool without an image runs on the host from its archive, under its own account, with access only to its own places.
- **INS-4.14.** The image of the bundled provider is built by `ornis`: only the provider's own program, verified as IDP-4.3, over an
  empty base, reproducible and signed as a file of `ornis`. So it is the same program as in the other doors (INS-1.2). It is
  `provider/ornis-provider-<version>-<platform>.oci` in the package of the row, and is not attached apart.
- **INS-4.15.** During a preparation (IDP-4.4), the provider is published only on the loopback address of the host.
- **INS-4.16.** Phase 1 checks that the engine can publish the ports chosen. With a rootless engine it states the setting of the system for ports
  under 1024, or offers the ports of NET-4.2 with 11443 for Ceyx; one address per name (NET-5.4) then needs that setting.
- **INS-4.5.** The server door offers only the rows "Own domain" and "Company certificate" of NET-1.2, never the local authority nor mDNS [Maintainer,
  decision 64]. Its names are records of the name server of the company, and the guide lists them.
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
  [Default]. Its first use (IDP-8.6) starts a session bound to that browser, which every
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
- **INS-6.4.** **Identity question.** The text, in the catalog of both languages, is, with no other word on the page than those of the sketch:

  | Part | English | Spanish |
  |---|---|---|
  | Question | "How will people sign in?" | "¿Cómo entrarán las personas?" |
  | First option, selected and marked as recommended | "With their fingerprint, their face or their PIN" | "Con su huella, su rostro o su PIN" |
  | Its help | "No passwords. Ornis takes care of everything and you invite each person." | "Sin contraseñas. Ornis se encarga de todo y usted invita a cada persona." |
  | Second option | "With the company account" | "Con la cuenta de la empresa" |
  | Its help | "If your team already signs in to its programs with a work account. You will need the person who manages those accounts." | "Si su equipo ya entra a sus programas con una cuenta del trabajo. Necesitará a la persona que administra esas cuentas." |

  The maintainer approved this text (decision 66). The first option is the bundled provider. With the second, the assistant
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
  [To verify on a real phone, before the release that brings it]. Where it does not work, the page offers the first way alone.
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
| `ORN_INS_ENGINE_UNSUPPORTED` | INS-4.2, INS-4.8 | The container engine lacks what Ornis needs |
| `ORN_INS_PLATFORM_UNSUPPORTED` | INS-1.9 | The row does not include this platform |
| `ORN_INS_UNVERIFIED` | INS-1.3, INS-1.10, INS-4.8 | A file failed its signature, checksum or admission |
| `ORN_INS_SPACE` | INS-5.1 | Not enough free space |
| `ORN_INS_SYSTEM_VERSION` | INS-5.1 | Operating system older than the reference |
| `ORN_INS_PORT_IN_USE` | INS-5.1, INS-5.6 | A port of NET-4.2 is taken |
| `ORN_INS_FOLDER_TAKEN` | PRC-5.9 | A folder of the installation was there, and is not of the system or holds something |
| `ORN_INS_ORNIS_ABSENT` | INS-3.9 | `ornis` does not answer the installer of a later row |
| `ORN_INS_NAME_UNRESOLVED` | INS-5.2 | A name does not resolve to this computer |
| `ORN_INS_LINK_REQUIRED` | INS-6.2 | A first-start step without its link |
| `ORN_INS_FIREWALL_REFUSES` | INS-5.2, NET-1.6 | Another rule of the firewall of the computer refuses the other devices |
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
| 26c | A later package with `ornis` stopped, and with the lock taken | `ORN_INS_ORNIS_ABSENT`; `ORN_ADM_BUSY`; nothing changed | INS-3.9 |
| 27 | The account of `ornis` opens the socket of each engine; `inspect` of every container; a request to the engine helper with a path, an image or an option | Refused; none mounts the socket; refused | INS-4.7 |
| 28 | Docker with the classic image store; an image with the same tag already in the engine | `ORN_INS_ENGINE_UNSUPPORTED` before any change; the digest decides | INS-4.8 |
| 29 | Podman 4.3; no Compose provider; cgroup v1; Docker Desktop; the engine upgraded under an installation in use | The cause with its step; services back, or the notice | INS-4.2 |
| 30 | A leaf renewed, rootful and rootless | The service presents the new one, without a new container where `tls_reload` is `signal` | INS-4.11 |
| 31 | `inspect` of every container; an override file beside the Compose file | Every item of INS-4.9; the override is not read | INS-4.9, INS-4.10 |
| 32 | SELinux enforcing: a place of Mergus read by Accipiter, a backup, a restore, every unused volume deleted | All work; nothing lost | INS-4.12 |
| 33 | A row whose Mergus has no image | Installed and backed up | INS-4.13 |
| 34 | A preparation, rootful and rootless, seen from another device | The provider does not answer | INS-4.15 |
| 35 | `linux-arm64` with a row that does not list it | `ORN_INS_PLATFORM_UNSUPPORTED`; nothing changed | INS-1.9 |
| 36 | A package with `row.json` altered, a file more, one missing, a link, and one byte changed in a module | Refused, each naming the file; nothing changed | INS-1.10 |
| 37 | A row of 3 GB: every part, and one missing | Installed; the missing part named and nothing changed | INS-1.12 |
| 38 | The installer with its package beside and no network; alone, with a network | Installed with no connection; the package downloaded | INS-1.13 |
| 39 | An office with a company certificate moved to the server door, and back | Same address, passkeys and history | INS-1.11 |
| 40 | The first start of the server door; its answers file with an internal address, and with both forms of `server.address`; one of the office door with a key `server.*` | No internal address offered; `ORN_CFG_INVALID` naming the key, three times | INS-4.5, CFG-1.4 |
| 41 | A rootless engine that cannot publish 443, without the setting and with it | 11443 offered for Ceyx, and the installation works; 443 | INS-4.16 |
| 42 | Three upgrades of the server door | Only the images of the installed row and of the previous one are left | INS-4.7 |
