# Processes, privileges and recovery

## Purpose

This file states which processes an installation runs, who starts them, with which rights, how
scheduled work runs, and how an interrupted task is finished after a crash or a power loss.
`ornis` is one light program, never in the path of the data.

## Depends on

[`installer.md`](installer.md) (INS), [`addresses.md`](addresses.md) (NET),
[`console.md`](console.md) (ADM-7), [`../delivery/runtime.md`](../delivery/runtime.md) (DLV-7,
DLV-8).

## PRC-1 One process per service

- **PRC-1.1.** Each service (Ceyx, Accipiter, the bundled provider, Nucifraga, and a tool's
  `commands.serve`) is its own process with its own account. Other tools run only when called.
  Every command of a module (`commands.*`) runs under the account of that module, never under that
  of `ornis` or of a helper: phase 1 registers each as a unit or service run on demand,
  `ornis-<module>-<command>`, that `ornis` may start (PRC-2.5), and in the server door they run through
  the engine. On Windows a command that runs while the module is stopped is run by the service of
  that module, `ornis-service-host` receiving as start argument which command of the release sheet
  to run in place of `commands.start`, so that the account is the same; one that runs while the
  module serves has its own service, and the updater adds its account to the permissions of the
  places and secrets of that module. In the trial door and in the installation of INS-3.5, everything runs as that user,
  and this rule and PRC-5.6 do not apply; INS-3.5 states that limit.
- **PRC-1.2.** `ornis` is one more process, always on, with its console inside it, under its own
  unprivileged account. Target: less than 50 MB of private memory (PRF).
- **PRC-1.3.** In the office and server doors, if `ornis` stops, every service keeps working and
  the service manager starts `ornis` again. In the trial door, services stop with `ornis`.
- **PRC-1.4.** Persons who view or author dashboards install nothing: they use a browser.
- **PRC-1.5.** **Commands in the server door.** Each `commands.*` of a module, except `commands.start` and `commands.probe`, runs in a new
  container of the same image digest, user, limits, secrets and mounts as its service, plus the folder of `{destination}` or `{source}`, and
  without a network. It is removed when it ends. A running container cannot receive another folder, and a stopped one cannot run a command.
- **PRC-1.6.** **Orders to a running module** (DLV-7.9). They run under the account of the module; in the server door, inside the running
  container of the service, as operation 7 of INS-4.7, with no other user, variable or privilege.
  1. The file goes to the folder `orders` of the service, outside its state and every backup, which only the account of the module can read and only `ornis` can
     write; the container has the folder mounted read-only from its start, as INS-4.11 does. `ornis` deletes the file when the command ends, and at its own next start after a power cut.
  2. The command has 2 minutes [Default] and then is ended. Only the exit code 0 within that time is "done"; anything else is
     `ORN_PRC_ORDER_FAILED`. An order with `{file}` is repeated every hour, and when an administrator asks, until it is done; `ornis` makes its file again from its record.
  3. `ornis` reads at most 4 KiB of the standard output, keeps no output of an order in any log, and refuses one that is not what DLV-7.9 says.
  4. The record says the order, the module, the persons and the result. The result is the word of the module: what a module that lies cannot give back
     is the sign-in, which the provider holds.

  How each engine runs it is proved in the first commit of its implementation. [To verify]

## PRC-2 Who starts what

- **PRC-2.1.** **Office door:** the service manager of the system starts every service at boot and
  restarts it on failure: systemd on Linux, launchd on macOS, and on Windows the Service Control
  Manager. On Linux and Windows it runs `ornis-service-host`, one instance per service, which runs the module and keeps its log (PRC-8.6). On Windows it
  does so in a process group and a job object of its own, and turns the stop request into the event of DLV-7.2.
  A service that was asked to stop stays stopped, whatever its exit code, and has its `stop_seconds` also when the computer shuts
  down. No service decides how long the others wait for it: that limit is kept outside its account (PRC-2.4).
- **PRC-2.2.** **Server door:** the container engine, as the Compose file states, with
  `commands.probe` as health check. The containers have no start policy at boot: one unit of the system, which checks the hold (PRC-7.3),
  asks the engine helper (INS-4.7) to start them in the order of PRC-2.4 once the engine answers. While the engine runs, it starts a
  failed container again.
- **PRC-2.3.** **Trial door:** `ornis` starts them as child processes and stops them when it ends.
- **PRC-2.4.** Start order: bundled provider, Accipiter, Ceyx, Nucifraga, each after the previous
  `commands.probe` ends with 0; stop order is the opposite. The wait also ends when the previous one is held, has ended with a failure, or is `ORN_PRC_SERVICE_DOWN`
  (PRC-2.6): then the next one starts, because each service must be able to start alone and say what it lacks. The service of a tool (`commands.serve`) has no place in it: it starts once the
  updater has settled its own operation (PRC-5.5), waits for no other, none waits for it, and it stops first.
- **PRC-2.5.** `ornis` may start, stop and restart only the services of its installation: on Linux
  and macOS by asking the updater (PRC-5.2, operation 6), on Windows by the permissions of each
  service, in the server door by asking the engine helper (INS-4.7). On Linux `ornis` has no polkit right:
  the right to manage units also starts a transient unit as root. On Windows each service gives
  `ornis` only the rights to query, start and stop; the updater and the helpers give only query.
- **PRC-2.6.** A service whose probe has not ended with 0 within 2 minutes of its start [Default], or that its manager
  no longer restarts, is `ORN_PRC_SERVICE_DOWN`, with the name of the service and since when it does not answer. The console shows it with the
  last cause that the service reported and the way out; the other services keep working.

## PRC-3 Pause

- **PRC-3.1.** Where Ornis runs on a person's own computer, a small agent of that person's session
  shows an icon beside the clock with "Pause Ornis" and "Resume". It acts only after the person is
  signed in as an administrator of the installation. Pausing stops, in the order of PRC-2.4, every
  service but the bundled provider, so that an administrator can sign in to resume; the console
  stays reachable. Where the desktop shows no such icon, the console and a
  desktop launcher offer the same.
  - *What it knows.* The icon runs with the rights of the person and reads nothing of the installation. Ornis is paused for it while the service of NET-4.7 runs, which the service manager says to anybody; on Windows
    the persons of the computer may ask only the state of that one service. So it says so also during the pause of a task, when "Resume" leads to its progress. While Ornis is not paused it says only its name: it cannot know that everything works.
  - *Where it goes.* To `console.json`, `{"version":1,"host":"<host>"}`, beside the folder of the programs, which the updater writes in operation 4 of PRC-5.2 and everybody may read. It opens only `https://<host>:7443`, at the page of the
    pause. It keeps no session and no secret, and gives no order.
  - *How it starts.* The packages bring its entry in the session of each person and the launcher in the menu of applications.
- **PRC-3.2.** **What a pause is.** It lasts until an administrator resumes it: a restart of the computer or of `ornis` does not end it. Meanwhile
  Ceyx's name shows the page of NET-4.4 with `page.paused.title` and no hour, since nobody knows it. The console says `console.home.paused` in
  the head of the page, with "Resume", never "Everything works" nor a fault: a service stopped by the pause gives no notice. Scheduled work goes on, and the services
  stay stopped after a backup. Pausing and resuming are recorded. With a severe notice open, the notice takes the head and the pause follows it. Nothing else resumes Ornis.
  It is kept in `pause.json` (PRC-7.4), which the start check of PRC-7.3 reads as the hold: a service that it names does not start, neither at boot nor by hand, except when a task opens it (PRC-7.8). It is in no backup, and
  a restore neither ends a pause nor brings one. To pause and to resume, the session of an administrator is enough: the page says what stops before the order (EXP-3.2).

## PRC-4 Scheduled work

- **PRC-4.1.** Scheduled work (backups, the restore test, renewals, reviews) runs at the quiet hour
  the administrator chose (default 02:30 local time). On a day when that hour does not exist, it
  runs at the first minute after the change; when it happens twice, at the first. Work starts up to 15
  minutes [Default] after its hour; later, it is missed. It runs at most once per local date; a last
  run more than one day in the future (the clock was wrong) is ignored. The local date of a run is the one it had in its own zone when
  it ran, kept with it: a later change of zone does not give that date again.
- **PRC-4.2.** Work missed while the computer was off runs at the next start only if it does not
  pause anyone; a backup that pauses runs at the next quiet hour, and a notice says it was
  missed. "Off" includes asleep and `ornis` stopped. Work missed on several days runs once; the notice
  is one, with the count of the days (NTC-1.5).
- **PRC-4.5.** **A new quiet hour** counts from the next time that it arrives. The change itself neither runs work nor counts any as
  missed.
- **PRC-4.7.** **A change near the hour.** Work of the old hour, or of the old zone, counts as missed only when its 15 minutes (PRC-4.1) had ended before `ornis`
  first saw the change. Otherwise it is work of the new hour.
- **PRC-4.6.** **A new time zone** is as a new quiet hour (PRC-4.5): the hour counts from the next time that it arrives in the new
  zone. What was already missed in the old zone before the change is still told, once. When the zone changed while `ornis` was
  off, what it missed is counted in the old zone up to the instant of the start. The zone is kept in `schedule.json` with the quiet hour.
- **PRC-4.3.** Times shown to a person name their time zone. It is that of the computer, read again
  at each use; when it cannot be read, `ornis` uses UTC, for the quiet hour too, and the times
  shown say UTC. A time is written `2026-12-23 02:30 (America/Bogota)` in both languages, with the
  offset, `(UTC-05:00)`, when the zone has no IANA name.
- **PRC-4.4.** Lifetimes of links and locks use a monotonic clock. When the system clock moves
  more than 5 minutes from the time of the last trusted answer (a certificate, the table), `ornis`
  shows a severe notice. While the computer is on, the time expected is that of the last trusted
  answer plus the monotonic time since it. After a restart, only a clock earlier than the last
  trusted time by more than 5 minutes raises the notice, until the next trusted answer. The notice is solved when a
  trusted answer is within 5 minutes of the clock.

## PRC-5 Privileges

- **PRC-5.1.** Programs live in versioned folders that only the updater can write. Service
  definitions point to a stable path.
- **PRC-5.2.** **Updater.** Phase 1 installs one small privileged service with a fixed interface
  [Maintainer, decision 36]. It does exactly these operations, and refuses every other request:
  1. **Apply a later row** that `ornis` placed in the staging folder (UPG-1.1). A withdrawn row is
     accepted only as an intermediate step of UPG-1.6, with the services held (PRC-7.3).
  2. **Return** to the row that the updater itself recorded as the previous one (UPG-1.5, ADM-5.2).
  3. **Install the row of a backup** (BKP-5.3), after verifying itself the signature of the
     backup's manifest, with the services held. `ornis` hands over only the manifest and its
     signature. Where an installation is complete, the updater accepts only the signing keys it
     recorded itself when they were created. A fingerprint from outside is accepted only before the
     first installation is complete, or from `ornis rescue`, run by an administrator of the computer.
     The updater itself records that an installation is complete, when the first start ends with its
     first signing key recorded; only operation 5 undoes that. It accepts the rescue only on a
     connection whose caller the system reports as root or as an elevated administrator.
  4. **Prepare the address**, at the first start and at every later change of address, range,
     exposure, port or root: trust or remove the root (NET-2.5), write the firewall rules of
     NET-5.1 and NET-5.9, and the names of NET-2.10. The updater checks by itself that the root has the critical name constraints of
     NET-2.3 for the names of this installation and nothing more, that each range meets NET-5.1, and
     that each port is one of NET-4.2 or NET-4.5. `ornis` gives it only the label `<installation>`:
     the updater checks it against NET-2.1 and builds the names of NET-4.1 itself, always under
     `.local`. With an own address, `ornis` gives also the host of the console, `admin.<address>` (NET-4.1): the updater checks its form and writes it, or the one that it built, in `console.json` (PRC-3.1), which goes with the uninstallation. The root is the one that the issuing helper says it has, asked by the updater itself: another is refused, whatever `ornis` gives. It trusts one root at a time and removes only a root that it trusted itself, found by
     the fingerprint it recorded.
  5. **Uninstall** (ADM-8.1), only on a connection whose caller the system reports as root or as an elevated administrator, as the rescue of operation 3. From `ornis` it is refused: whoever
     controls `ornis` would otherwise delete the installation and its evidence with one message.
  6. On Linux and macOS, start, stop and restart a service (PRC-2.5): only the exact names that it
     wrote itself when it installed the row, never its own nor that of a helper.
  7. **Write one secret or one certificate** of a service (PRC-5.7).
  8. **Allow a folder** for backups or seals: it creates `ornis-backups` or `ornis-seals` inside the
     folder chosen, gives the account of `ornis` access to that new folder only, and adds only its path to the
     unit. When the folder is on a disk of its own, the unit names the place where that disk is mounted, so that a disk taken out and connected again is seen without a start of
     `ornis`; a disk that is not there stops no start, and the rights of the folder go on being the limit of what `ornis` writes. It refuses a link, a folder reached through one, the root of the system disk, and a folder
     of the system, of programs, of state or of secrets, with `ORN_PRC_FOLDER_REFUSED`. It refuses also:
     - a folder that is not of a disk of this computer: on Windows, any path that does not begin with the
       letter of a disk, and the letter of a network drive. It is refused by its text, before anything is opened;
     - a folder that an account of the installation owns or can replace, or that is inside one: that account could
       put a link there later. On Windows, where the right is on the new folder itself and no program with more rights opens
       its path again, this is a folder that such an account owns or that its list of rights names, and not one that is open to
       everybody, as the folders of a second disk usually are;
     - another spelling of a closed folder: what is compared is the path that the system gives for the folder
       once it is open. The new folder is made, checked and given on that open folder, never again by its path;
     - a folder of a disk that keeps no owner of its files, as exFAT and FAT32 do. The one exception is exFAT on Windows, for the
       backups: they are encrypted and signed, so whoever has the disk can delete them and neither read nor change them. The
       folder is made without rights of its own, and before it is used the person reads `folder.no-owners`. FAT32 is refused also
       there, because no file of it may have 4 GiB, and so is any of them for the seals, which each module keeps from the others (BKP-4.5);
     - on Linux, a folder of a disk that the desktop mounts when a person signs in, instead of the system at every start: the
       backups of the night would find no disk. The system mounts it when its service manager has that mount from its configuration.
     The answer of these last two says which it was, with its own next step.
     *Given again*, to the folder in use of the backups or of the seals that lost its permission: the same checks, and nothing is made. A folder that is not there, or one of the backups without its `ornis-folder.json`
     (BKP-1.10), is refused: the empty place of a disk that is out is a folder of the disk of the system. `ornis` asks for it once, starts again at most once because of it, and not again until it can write there or another folder is chosen.
     *Only to read*, for a restore (BKP-5.1): the folder chosen has an `ornis-backups` already, or the answer says that there is none. The updater makes nothing, adds nothing to the unit, and changes neither the folder of
     the backups nor that of the seals. It gives the account of `ornis` the right to read that `ornis-backups` and, in it, the files with a name of a backup, opened one by one without following a link. What it refuses is the same, but for a disk
     that keeps no owners or that the desktop mounted: a backup is encrypted and signed, and it is read only now.
     When the right cannot be given to a file, as on a disk that is mounted only to be read, the others go on, and `ornis` still tries to read it.
     A folder that the unit hides from `ornis`, as a home, has no files for it: the page says what to do (`restore.none-in-folder-hint`), with `/srv/ornis-copies` or `C:\ornis-copies` as the example.
  9. **Turn the bundled provider on or off** (IDP-4.2).
  10. **Open a held service for `ornis` only**, and end that (PRC-7.8).
  11. **Renew the folder of the bundled provider** (IDP-4.7). The request has no field. The updater sees by itself that the service is stopped and that no process of its
     account runs, or refuses. As the account of the provider, with its environment, and with the program of the installed row, it exports the data and imports them into a new empty
     folder beside the old one, both closed to every other account, and then exchanges the two by name. It deletes the export and the old folder when the provider has answered its
     probe from the new one; if it does not answer, or a step fails, the old folder goes back. Its journal finishes or undoes this after a cut (PRC-5.5), so there is always one
     whole folder in use. Without room for the copy it changes nothing and says so.
  12. **Record a signing key** of the backups: one fingerprint, only on a connection whose caller the system reports as root or as the system itself, so never from `ornis`.
     The backup helper asks for it each time that it makes a signing key, and at its next start when it had no answer; before the answer that key signs nothing. On a computer
     without an installation, the keys that a restored file brings are recorded when they take their place.


  A row also brings the updater and the helpers: the updater installs their new version beside the
  running one, and the new one takes over only after it answers its own probe (UPG-1.7).
- **PRC-5.3.** **Issuing helper.** The intermediate key of the local authority and the key of the
  DNS permission are readable only by one helper account, which signs leaf certificates for the
  names of NET-4.1 and updates the challenge records (NET-3.7, NET-3.8), and nothing else. It records the label
  `<installation>` when it creates the authority, and refuses another until the authority is made again.
  It has two calls, each open to one account (ARC-1.3): `ornis` asks for the authority, its sealing, a new intermediate and the challenge records; only the updater
  asks for a leaf (PRC-5.7), and which root there is, so an `ornis` that was taken over gets no certificate for a key of its own from the authority that the devices trust.
  It can still order a new authority and seal it to a recovery key of its own (NET-2.9 needs this when the key is lost). That root permits only the names of this installation,
  and no other device trusts it until a person installs it there.
- **PRC-5.4.** Linux units set `NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome`,
  `PrivateTmp`, and write access only to the declared state; on Windows, each service runs as a
  virtual service account and secrets have explicit, non-inherited permissions; on macOS, each
  runs as its own `_ornis-<service>` user with files of mode `0600` and folders `0700`.
  The backup helper is run by the system and keeps only what reading and writing the places of others needs: on Linux the capabilities for files, with no network of
  any kind and nothing writable but those places, and on Windows the privileges for backup, restore and ownership.
  On Windows each service also declares to the system the only privileges that it keeps: `SeChangeNotifyPrivilege` for
  `ornis` and every module, so that none can take the identity of another program that calls it, and for the updater
  only those that its operations use.
- **PRC-5.5.** **What the updater trusts.** Before it verifies a file (INS-1.3), the updater copies
  it to a folder that only it can write, and it installs only from there. It keeps its own highest
  verified table (UPG-2.2) and refuses a lower one, whatever `ornis` gives it. It keeps its own durable journal and, at boot, finishes or
  undoes its own operation before `ornis` starts, so that a power cut while `ornis` itself is being
  replaced never leaves it without a program. When it can do neither, for example because the disk fails, no service of a module starts, because its programs may be
  half replaced. `ornis` starts, and its console shows `task.unsettled`. The updater tries again every minute, with no restart, and the services start when it ends.
- **PRC-5.6.** **Backup helper.** One privileged helper with a fixed interface reads or writes the
  declared places (DLV-9.1) and the secret files of one service of the installation, sets their
  owner and permissions, and builds or opens the backup of BKP-2.1. It also makes, puts back and deletes the copy of UPG-1.17. Secret files leave it only encrypted to
  the recipients of BKP-2.2, and return only from a backup whose signature it verified; it alone holds the
  identity of the installation key and the backup signing key, so `ornis` never reads a secret of a
  service nor signs a backup. It builds the tar, computes every checksum, writes `manifest.json` with
  the row that the updater recorded, signs it, and hands `ornis` only the encrypted stream: it signs
  nothing that `ornis` wrote. On a restore it accepts the signing keys and the fingerprints that the
  updater accepts (PRC-5.2, operation 3), read from the updater and never from `ornis`. It parses no
  other content and runs no command. It never follows a link: a link, a device, a pipe or a socket inside a place, or an
  entry of a restored part that leaves the place, is refused, and the backup or the restore fails
  naming it (`ORN_BKP_INCOMPLETE`).
- **PRC-5.7.** **Writing secrets.** `ornis` never writes in a secret place. The updater does, in the
  place that the release sheet of the installed row declares, never in a path given by `ornis`:
  1. a generated secret (DLV-6.7) is made by the updater and never leaves it. One that exists is never replaced: a module may
     protect its data with it, and no field of C6 says yet that it accepts a new one (SEC-5.1);
  2. a certificate is kept only while it is of the key beside it, of this label and of the root in force, besides its dates (NET-2.7);
     a leaf key is made by the updater, which gives the issuing helper only a certificate signing
     request, and writes the certificate it receives. For a public certificate, `ornis` carries that
     request to the authority;
  3. the client secret of a service, or the key of a company certificate (NET-3.6), is received from
     `ornis`, which keeps no copy.
  4. in a rotation, the updater keeps the client secret that it replaces until that task ends (SEC-5.4).

  The file is written whole beside the old one, given its owner and permissions, and then takes its
  place. The secrets of `ornis` itself are in its own secret folder, that only its account reads.
- **PRC-5.8.** **What the updater keeps**, in a folder that only it writes:
  1. `installed.json`: `{"version":1,"row":"<version>","previous":"<version>" or null,"door":"<door>","provider":true or
     false,"complete":true or false,"trust":{"root":<n>,"timestamp":<n>} or null}`, `null` before 0.4.0;
  2. `journal.json`: `{"version":1,"task":"<identifier>","operation":"<name>","from":"<version>" or null,"path":["<version>"],
     "row":"<version>" or null,"step":"<identifier>","committed":true or false}`;
  3. `permission.json` (PRC-7.8), the highest table that it verified, `compatibility.json`, and the trust material that it used last, `trust/`;
  4. `address.json`: `{"version":1,"installation":"<label>","root":"<sha256 of the certificate>" or null,"rules":[…],"closed":["<module>"],"hosts":["<line>"],"trust":[…]}`: the
     root that it trusted, what it changed in this computer to trust it, every firewall rule that it wrote, the services whose ports are closed (PRC-7.8) and the lines of NET-2.10. It is written before each change, so a power cut leaves
     nothing that it does not know, and only what it names is ever removed. The form of `rules` and of `trust` is a schema beside the code. What it
     records as trusted is so in the store that programs read, and not only in the files that this store is made from. What it added is removed also from a file that somebody changed since; when it cannot tell its own part, it stays
     recorded and the operation says that it failed.

  5. `signing-keys.json`: `{"version":1,"fingerprints":["<sha256>"]}`, the signing keys of the backups (operation 12), only added to.

  The commit of UPG-1.11 is the replacement of `journal.json` by one with `committed` `true`. `installed.json` is written after it and from
  it, also at boot when a power cut came between both. `trust/` is written before its versions. An updater reads what every earlier
  one wrote.

- **PRC-5.9.** **Names and folders of the office door.** `<module>` is the name of the release sheet, and `provider` for the bundled provider.
  `ornis` itself uses `ornis` in its place.

| What | Linux | Windows |
|---|---|---|
| Programs | `/opt/ornis/programs/<row>/<module>/`; the stable path is `/opt/ornis/programs/current` | `C:\Program Files\Ornis\programs\<row>\<module>\`; `current` beside the rows |
| Configuration (`{configuration}`), `<module>.toml` unless the row names it (`configuration_names`) | `/etc/ornis/<module>/<module>.toml` | `C:\ProgramData\Ornis\configuration\<module>\<module>.toml` |
| `{destination}` and `{source}` of a command | `/var/lib/ornis/exchange/<module>/` | `C:\ProgramData\Ornis\exchange\<module>\` |
| State | `/var/lib/ornis/state/<module>/<place>/`; that of `ornis`, `/var/lib/ornis/state/ornis/` | `C:\ProgramData\Ornis\state\`, the same |
| Secrets | `/var/lib/ornis/secrets/<module>/` | `C:\ProgramData\Ornis\secrets\<module>\` |
| Logs | `/var/log/ornis/<module>/` | `C:\ProgramData\Ornis\logs\<module>\` |
| Staging; what the updater keeps | `/var/lib/ornis/staging/`; `/var/lib/ornis/updater/` | `C:\ProgramData\Ornis\staging\`; `...\updater\` |
| Call of the updater | `/run/ornis-updater/call` | `\\.\pipe\ornis-updater` |
| Service | `ornis-<module>`; on demand `ornis-<module>-<command>`, with `-` in place of `_`; `ornis` and `ornis-updater` | The same |
| Issuing helper: service and account | `ornis-issuing-helper` | The same; `NT SERVICE\ornis-issuing-helper` |
| Issuing helper: its folder, that only its account opens | `/var/lib/ornis/secrets/issuing-helper/` | `C:\ProgramData\Ornis\secrets\issuing-helper\` |
| Issuing helper: its two calls | `/run/ornis-issuing-helper/ornis`, `/run/ornis-issuing-helper/updater` | `\\.\pipe\ornis-issuing-helper-ornis`, `\\.\pipe\ornis-issuing-helper-updater` |
| Backup helper: service, run by the system | `ornis-backup-helper` | The same |
| Backup helper: its folder, that only the system opens, with `keys.json` | `/var/lib/ornis/secrets/backup-helper/` | `C:\ProgramData\Ornis\secrets\backup-helper\` |
| Backup helper: its call, that only `ornis` opens | `/run/ornis-backup-helper/call` | `\\.\pipe\ornis-backup-helper` |
| Backup helper: its call for BKP-2.11, that only an administrator of the computer opens | `/run/ornis-backup-helper/administrator` | `\\.\pipe\ornis-backup-helper-administrator` |
| Account | `ornis-<module>`, also for its commands; `ornis` | `NT SERVICE\<service>` |

  1. The folders of Windows are those that the system states for programs and for shared data, `C:` being only the usual disk.
  2. Every folder down to that of a module belongs to the system, and no service can rename or replace one. `ornis` writes the configuration of a module, which
     only that module reads. Only the updater writes the programs and the secrets, and only `ornis` writes in the staging folder.
  3. **A folder that was already there.** Any person of the computer can make a folder in `C:\ProgramData`. When phase 1 finds one of these folders and its owner is not the
     system or its administrators, or it is a link, or it holds anything, nothing is installed: `ORN_INS_FOLDER_TAKEN` names it. So
     undoing an installation deletes only what it made. A folder above them that is of the system, such as `/var/log`, may be writable by a
     group of the system, as some distributions have it, but never by everybody.
  4. The updater makes its socket itself. It is never passed to it by the service manager, because the system would then report the account of the manager
     and not that of the updater (ARC-1.4).
  5. **The exchange folder** holds a copy of the state for a short time, so only that module and the system open it. The backup helper empties it before and after each
     use and at every start of the computer, and follows no link that the module left there (PRC-5.6).
  6. **The hold on Windows.** `ornis-service-host` runs with the account of the module, so the services of the computer (`NT SERVICE\ALL SERVICES`) may read `hold.json`
     `pause.json` and `permission.json`, also after each time that they are replaced, and may know whether they exist. Nothing else of those two folders opens to them. A file that is there and
     cannot be read, or an answer that does not tell whether it is there, counts as held.

## PRC-6 Memory limits

- **PRC-6.1.** The limit of a service is the greater of twice its `resources.memory_mib` and its share
  of 75 % of the memory of the computer, shared in proportion to `resources.memory_mib` [Default].
  Above 90 % of it for 5 minutes, `notice.memory-near-limit` appears. On Windows the limit protects the computer from a module that
  grows by mistake, and not from a hostile one: the service host has the account of the module, which can reach the job object.

| Door and system | Mechanism |
|---|---|
| Office, Linux | systemd `MemoryMax` |
| Office, Windows | Job object of `ornis-service-host` |
| Office, macOS | None; a notice when use passes the limit |
| Server | The engine's memory limit (cgroup v2) |
| Trial | None |

- **PRC-6.2.** **Processes and threads.** In the office door (in the server door, INS-4.9), each service of a module has at most 1 024 processes and threads together on Linux (`TasksMax`) and 128 processes on Windows (its job object) [Default], so that one that
  fails or is hostile does not leave the computer without them. The joint test measures the most that each module uses, and a limit is at least twice that; if it is not, the row does not pass.

## PRC-7 Interrupted tasks

- **PRC-7.1.** Every assistant writes a durable journal entry before each step.
- **PRC-7.4.** **Files of the state folder**, contracts of ARC-2.5: `record.jsonl`,
  `record-head.json` (ADM-6.4), `task.json` (the journal), `hold.json`, `pause.json`, `schedule.json`,
  `notices.json`, `names.json` (NET-2.6), `backups.json` (BKP-1.9), `stamps.jsonl` (BKP-4.7), `lock` and `run.lock`, both always empty, and `reserve` (PRC-8.4). From 0.4.0 also `versions.json` (UPG-2.2), `compatibility.json`, the
  highest table verified with its exact bytes, and `progress.json` (ADM-1.6). Each JSON file but the table is one object with `version`, `1`. The hold
  is `{"version":1,"task":"<identifier>","services":["<service>"]}`, and the pause `{"version":1,"since":"<instant>","services":["<service>"]}`; who paused is only in the record.
  The journal names a step by its identifier, never by its position: a step that this version does not know keeps the hold (PRC-7.2). On Linux and
  macOS the files have the mode `0600` and the folder `0700`, whatever the mask of the process.
- **PRC-7.10.** **The steps of a task.** The journal holds the identifiers of all its steps, in order, and no two of a task are equal: an assistant with
  a repeated one is refused before the first write. When this version does not have exactly the same steps in the same order, it neither
  finishes nor undoes the task, which keeps its hold (PRC-7.2).
- **PRC-7.11.** **A state folder of `ornis`.** `ornis` takes as its own only a folder that is empty or already has `run.lock` or `record.jsonl`; any other is
  `ORN_PRC_STATE_UNUSABLE`, and neither its mode nor its content changes. It opens no file of it through a link. At start it gives the modes of PRC-7.4 to the files of that rule which already exist.
- **PRC-7.7.** **What is on the disk.** A write of the journal or of the hold is on the disk, content and name, before the next step
  begins, on every system. When it fails, `ornis` does not suppose which of the two contents is there: it reads the file again, and if it cannot, both are
  possible and nothing that would make either of them false is done.
- **PRC-7.5.** **Command line.** `ornis run --configuration <folder> --state <folder>`, both
  mandatory, and `ornis --version`. Exit codes: 0, stopped cleanly; 1, the configuration or the start
  failed; 2, wrong arguments, with only the command lines of `ornis`, one in each line, on standard error. `ornis allow-new-recovery-key` is of BKP-2.11. An error of `run` is one log line on standard output, and also its
  text on standard error when that is a terminal.
- **PRC-7.6.** **One at a time.** Before it reads anything else of the state folder, `ornis run` takes the exclusive lock
  of the system on `run.lock` and keeps it until it ends; the system frees it if the process dies. A second
  `run` on the same folder ends with `ORN_PRC_ALREADY_RUNNING` and changes nothing, so it never undoes
  the task of the first. Then a state folder that cannot be used, or a file of it that is damaged or of an unknown
  version, ends the start with `ORN_PRC_STATE_UNUSABLE` or `ORN_PRC_STATE_UNKNOWN`: `ornis` never
  repairs, replaces nor deletes it. An altered record is not one of them: ADM-6.5 applies.
- **PRC-7.2.** At start, before any held service, `ornis` reads an unfinished journal and either finishes
  or undoes the task, as the journal allows, then shows the outcome in the console and records it
  (ADM-6). A task that can be neither finished nor undone keeps its hold, and `ornis` goes on
  running, so that the console shows `task.unsettled`; it is also an error line of the log.
- **PRC-7.12.** **Files of the people**, contracts as those of PRC-7.4, the first three with the bundled provider only. Their schemas are beside the code.
  1. In the state folder, `people.json`: the issuer, and for each person its subject, name, mail address, role, how far it came, whether it is deactivated, removed or waits for a
     confirmation (ACS-6.5), the passkeys that `ornis` knows with the issuer of each, what the provider still has to be told, and its last sign-in; and the last review (ACS-3.8). It is
     what the rules call the role that the record keeps.
  2. In the state folder, `links.json`: for each link (IDP-8), its SHA-256, what it is for, its person, its two lengths, how it ended, and the SHA-256 of the cookie of the browser that used it. Neither a link nor
     a cookie is ever in it.
  3. In the secret folder of `ornis`, `provider-client-secret` (IDP-4.8) and `login-codes.json`, with only the codes that are neither used nor voided (IDP-8.5).
  4. In the state folder, and only on the paths `company` and `bridge`, `last-administrator.json`, `{"version":1,"signed_in":"<instant>" or null,"is_empty":<true or false>}`: the last sign-in of a member of the group of
     administrators, and whether the provider says that the group is empty (ACS-5.3).
  A change is on the disk before the provider is told of it, and a task that a cut left is finished from these files. When one is damaged, `ornis` guesses nothing (`ORN_PRC_STATE_UNKNOWN`): nobody receives a role, and
  the way out is a restore. All are in every backup, and IDP-8.8 holds after a restore.
- **PRC-7.13.** **Files of an own domain**, contracts as those of PRC-7.4. Their schemas are beside the code.
  1. In the secret folder of `ornis`, `acme-account.json`: the directory, the address of the account, its key, the address of the terms accepted, who accepted them and when.
  2. In the state folder, `orders.json`: for each name, its open order, the window and the instant of its renewal, how many times it failed and the instant before which nothing is asked.
  3. In the folder of the issuing helper, `dns-permission.json` (NET-3.8) and `challenges.json`, the values that it added and did not delete yet.
  The first two are in every backup. The permission is in the backup too, encrypted (SEC-2.3), and after a restore it is tried before it is used.
- **PRC-7.3.** **Hold.** Before the first step that touches the state or the programs of a service,
  `ornis` writes a durable hold; also before it undoes such a step. The unit of systemd and `ornis-service-host` check it, so a held
  service does not start, neither by itself after a power cut nor by hand, except as PRC-7.8 allows. In the server door
  the hold removes the container and keeps its state, so that no command of the engine can start it; the engine helper creates it again when the hold ends.
  On macOS the office door brings its own check with the door (INS-1.7). The hold is removed only
  when the task is finished or undone.
- **PRC-7.8.** **Started for `ornis` only.** A task may start a service that it holds, for a backup, a restore, or step 6 of UPG-1.10. `ornis` asks the updater
  to open it for `ornis` only. The updater first makes the firewall refuse every other computer on the ports of that service, and then writes
  `permission.json`, `{"version":1,"task":"<identifier>","services":["<service>"]}`, in its own folder, which the unit, `ornis-service-host` and the
  engine helper read beside `hold.json`. The service keeps its address, its name and its certificate. The updater deletes the
  permission when the task asks for it, and at every start of the computer before any service starts, so that after a power cut the service is held
  again. It opens the firewall again only when no hold names the service, and checks that at each of its starts too. What a person does meanwhile on that same computer is lost if the
  task is undone: the page of the task says not to use Ornis until it ends (`task.wait`).
- **PRC-7.9.** **A file of a later version.** From 0.4.0, because a person may return to an earlier row, a program that reads a file of the state folder or an entry of
  the record ignores a member, a kind of notice or an action that it does not know, and keeps it when it writes the file again. An action
  that it does not know is shown by its key. A change that an earlier version cannot follow like this raises the `version` of the file: it is
  written only after the commit of UPG-1.11, the row says `restore_only` for `ornis` (UPG-1.15), and the file of before is kept beside it
  until the next upgrade, so that a return puts it back.

## PRC-8 Disk

Here 1 GB is 1 000 000 000 bytes and 1 MB is 1 000 000 bytes.

- **PRC-8.1.** The logs that `ornis` keeps of each service take at most 200 MB [Default]; the
  oldest are deleted first.
- **PRC-8.6.** **Who keeps them.** In the office door, on Linux as on Windows, `ornis-service-host` runs the module and writes both its outputs (DLV-7.4) in
  the folder of PRC-5.9, which only `ornis` and that module can read. It never makes the module wait: what it cannot write, because the disk is full
  or slow, is lost, and a line says how many lines were lost. A line longer than 64 KiB is cut [Default]. The stop signal and the exit code pass through it unchanged, and when
  it dies the module ends with it. These logs help to find a fault and prove nothing: a module that was broken into can change its own.
- **PRC-8.2.** When a disk that holds programs, state or logs has less than 10 % free, or less than
  5 GB, a lasting notice says so; under 2 GB, a severe one takes its place [Default]. Each folder is one cause. `ornis` never deletes state,
  a backup or an archive to make room.
- **PRC-8.3.** Every task that writes checks the room it needs before its first step. When the disk
  fills up in the middle, the task is undone (EXP-3.3) and the services start again.
- **PRC-8.4.** **Reserve.** So that a full disk never stops an undo, the state folder has the file `reserve`, of 1 MiB written in full [Default], made before
  the first task. When the journal, the hold or the record finds no room, `ornis` empties it, ends the task and its entry with that room, and makes it
  again when there is room. Without a whole reserve no task begins (PRC-8.3).
- **PRC-8.5.** **When the room of the reserve is lost too.** The reserve holds bytes that do not compress. The hold is removed only when no start would undo
  the steps again, over what the services wrote since: the journal on the disk says that every step is undone, or it is no longer there. The
  entry of the record alone is not enough. Until then the hold is there or stays. `ornis` tries again every minute by itself, with no
  restart and before any other task, after a lack of room and after any other failure of the disk, until neither the journal nor the hold is
  left; meanwhile the console shows what is missing.

## Fields and codes

| Code | Rule | Meaning |
|---|---|---|
| `ORN_PRC_ALREADY_RUNNING` | PRC-7.6 | Another `ornis` uses the state folder |
| `ORN_PRC_SERVICE_DOWN` | PRC-2.6 | A service does not start or does not answer |
| `ORN_PRC_ORDER_FAILED` | PRC-1.6 | A module did not do an order, or did not answer in time |
| `ORN_PRC_STATE_UNUSABLE` | PRC-7.6 | The state folder is missing or cannot be read or written |
| `ORN_PRC_STATE_UNKNOWN` | PRC-7.6 | A file of the state folder is damaged or of an unknown version |
| `ORN_PRC_FOLDER_REFUSED` | PRC-5.2 | The folder chosen cannot be used for backups or seals |

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Kill `ornis` during a query from Ceyx, office door | Query completes; `ornis` restarted | PRC-1.3 |
| 2 | Windows: stop a service from the Service Control Manager | Clean stop within `stop_seconds`, exit 0 | PRC-2.1 |
| 3 | Boot | Services start in the order of PRC-2.4 | PRC-2.4 |
| 3c | A tool with `commands.serve`, and the bundled provider that never answers | The tool serves; Accipiter waits 2 minutes and then starts | PRC-2.4 |
| 3d | The bundled provider held, and ended with a failure, at boot | Accipiter starts without waiting 2 minutes | PRC-2.4 |
| 3e | The disk refuses every write of the updater at boot, in the middle of an operation; then it works | Only `ornis` starts, with `task.unsettled`; within a minute the operation ends and the services start | PRC-5.5 |
| 3f | A module that puts a pipe, a link or a file of 1 GB in place of what says that it is ready, or that stops the process that waits | The next service starts after 2 minutes at most | PRC-2.4, PRC-2.1 |
| 2b | Windows: a module that ignores the stop request, or ends with a code that is not 0, once by the manager and once by the shutdown | Ended after its `stop_seconds`; not started again | PRC-2.1 |
| 3b | Ceyx cannot read one of its files and never starts | `ORN_PRC_SERVICE_DOWN` naming Ceyx; Accipiter keeps answering | PRC-2.6 |
| 4 | `ornis` account tries to start a service of another program | Refused | PRC-2.5 |
| 5 | Pause from the icon without signing in | Refused | PRC-3.1 |
| 6 | Quiet hour 02:30 on the spring change day | Runs once, after the change | PRC-4.1 |
| 7 | Computer off at the quiet hour | Backup at the next quiet hour; notice | PRC-4.2 |
| 7b | `ornis` started 14 and 16 minutes after the quiet hour | Runs; missed | PRC-4.1, PRC-4.2 |
| 7c | Clock set back one hour after the work of the day; clock corrected from one year ahead | Not repeated; runs at the next quiet hour | PRC-4.1 |
| 7h | The quiet hour changed at 22:00, from 23:00 to 02:30; the zone changed from Tokyo to Bogota after the run | No notice, no run by day; not again on that date | PRC-4.1, PRC-4.5 |
| 7i | On all the time: the backup ran in Bogota on 10 January at 02:30; at 15:00 the zone changes to Tokyo, 05:00 of 11 January | No notice and no run then; the next one is on 12 January at 02:30 in Tokyo | PRC-4.6 |
| 7j | Off for two quiet hours of Bogota, and started in Tokyo | One notice with count 2 | PRC-4.2, PRC-4.6 |
| 7k | The hour changed from 02:30 to 03:00 at 02:30, before the work began; `ornis` stopped at 02:29 and started at 02:40 with 05:00 as its hour | Nothing missed; one run, at 03:00; one, at 05:00 | PRC-4.7 |
| 7l | A state folder with files of others and mode `1777`; one of `ornis` with a record of mode `0644` | `ORN_PRC_STATE_UNUSABLE`, folder unchanged; starts, and the record is `0600` | PRC-7.11 |
| 7d | Off for three days | Work that pauses nobody runs once; one notice with count 3 for a backup that pauses | PRC-4.2 |
| 7e | Started without its folders, with an invalid configuration, and stopped by the system | Exit 2, 1 and 0 | PRC-7.5 |
| 7f | A second `run` on the same folder during a task of the first; the first killed, and a new `run` | `ORN_PRC_ALREADY_RUNNING`, task untouched; the new one starts | PRC-7.6 |
| 7g | State folder missing, without permission; `schedule.json` and `hold.json` cut short, and of version 2 | `ORN_PRC_STATE_UNUSABLE` twice; `ORN_PRC_STATE_UNKNOWN` four times; every file unchanged | PRC-7.6 |
| 8 | Updater given an older row, or one with a wrong signature | Refused; nothing changed | PRC-5.2 |
| 9 | Every service account, and that of `ornis`, reads every secret file | Only its own | PRC-5.4 |
| 10 | Power cut during an upgrade | At start, finished or undone; outcome shown | PRC-7.2 |
| 11 | A service over its limit, Linux | Stopped and restarted | PRC-6 |
| 12 | The updater asked for a row neither later, nor recorded as previous, nor of a verified backup; and for a command outside its list | Refused; nothing changed | PRC-5.2 |
| 13 | A file of the staging folder replaced after the updater read it | The verified copy is installed | PRC-5.5 |
| 14 | An older signed table given to the updater by `ornis` | Refused | PRC-5.5 |
| 15 | A service that plants in its state a link to a secret of another | Backup fails naming it; the secret is in no backup | PRC-5.6 |
| 16 | A command of a module, during a backup | Runs under the account of the module | PRC-1.1 |
| 17 | Power cut while a service's state is being restored | The service does not start until the task is finished or undone | PRC-7.3 |
| 17b | The state folder refuses every write from any point of a task on, with another error than a full disk; then it works | At the next start the task is wholly done or wholly undone, and the record says which | PRC-7.7 |
| 17c | A journal left by a version whose assistant had other steps before | Nothing done nor undone; the hold stays; `task.unsettled` | PRC-7.10 |
| 17j | `people.json` cut short, and with a person of a role that does not exist | `ORN_PRC_STATE_UNKNOWN`; the file and the provider unchanged | PRC-7.12 |
| 17k | Every file of `ornis` searched for a link, a cookie and a used code after an invitation, a rescue and a new registration | None found | PRC-7.12 |
| 17i | An assistant with two steps of the same identifier | Refused; no file written | PRC-7.10 |
| 17d | A power cut between the journal and the hold of a step | The service is held while that step is undone | PRC-7.3 |
| 17e | A held service opened for `ornis` only: reached from another computer; started by hand after a power cut; a power cut when the task has just ended | Refused; never starts; every device reaches it | PRC-7.8 |
| 17f | `versions.json`, `notices.json` and the record with a member, a kind and an action of a later version | Read, and kept whole after the next write; the record is not altered | PRC-7.9 |
| 17h | A return to a row before the one that raised the `version` of `notices.json` | The earlier `ornis` starts with its own file | PRC-7.9 |
| 17g | A power cut before and after each write of the updater, the commit included | At boot, `installed.json` says the row whose programs are there | PRC-5.8 |
| 18b | The state disk filled at each write of a task, at every point | Undone, with its entry in the record; the next task runs with no restart | PRC-8.4 |
| 18c | Another program takes the room of the reserve as soon as it is emptied, at every point | Every step undone and services working, or the hold stays until there is room; then it ends with no restart, with its entry in the record | PRC-8.5 |
| 18d | As 18c, and the computer starts again at every point after the last step is undone, once a service has written if it could start | What the service wrote is kept; no step is undone twice after a service worked | PRC-8.5 |
| 18e | As 18c, and then there is room, but one other failure of the disk at each point of going on | It ends by itself at a later try, with no journal and no hold | PRC-8.5 |
| 18 | Disk filled during a backup and during a restore | Task undone; services working; severe notice | PRC-8.2, PRC-8.3 |
| 19 | A service that writes 1 GB of log | At most 200 MB kept | PRC-8.1 |
| 19b | A disk that is full, and one that takes 10 seconds for each write, while a module writes 10 000 lines; a line of 1 MiB; the service host killed | The module does not wait, and a line says how many were lost; cut at 64 KiB; the module ends, and the service starts again | PRC-8.6 |
| 19c | The account of a module reads the logs, the configuration and the state of another, and renames its own folders of PRC-5.9 | Refused each time | PRC-5.9, PRC-8.6 |
| 19e | On Windows, with the real rights: no `hold.json`; one that names the service; one replaced; one that cannot be read; and a service that opens the record of `ornis` | Starts; held; held; held; refused | PRC-5.9 |
| 19f | A link left in the exchange folder to a secret of another module, and a cut during a backup | Never followed; empty after the start | PRC-5.9 |
| 19d | `C:\ProgramData\Ornis` made by a person before installing; `/var/lib/ornis` as a link | `ORN_INS_FOLDER_TAKEN`; nothing installed | PRC-5.9 |
| 19g | `/etc/ornis` of root with a file in it; `/var/log` with mode `0775` and a group of the system | `ORN_INS_FOLDER_TAKEN`, the file is still there; installed | PRC-5.9 |
| 19h | On Windows, the privileges in the token of a module, of `ornis` and of the updater while they run | Only the declared ones; no `SeImpersonatePrivilege` outside the updater | PRC-5.4 |
| 20 | The issuing helper asked for any other name, or for anything but a leaf or a challenge record | Refused | PRC-5.3 |
| 21 | System clock moved 10 minutes | Severe notice | PRC-4.4 |
| 22-1 | Pause, then restart the computer; a night with its backup; the first screen | Still paused, with the page of the pause; backup made and services stopped; "Ornis is paused", no notice of a service | PRC-3.2 |
| 22-2 | `pause.json` that names a service; one that cannot be read; a task that opens the service for itself; a restore during a pause | Does not start, at boot or by hand; the same; it starts for `ornis` only; still paused at its end | PRC-3.2, PRC-7.3 |
| 22-3 | The icon while a backup has its pause; with `console.json` absent, or with a host that is not of NET-4.1 | "Resume" opens the progress; it opens nothing | PRC-3.1 |
| 22 | Pause, then resume with a new sign-in | The provider kept running; every service back | PRC-3.1 |
| 22b | `ornis` asks for a transient unit, for `ornis-updater`, and for a unit of another product named `ornis-x` | Refused | PRC-2.5, PRC-5.2 |
| 22c | `ornis` asks to trust the root of an installation called as a public site, and to remove a root it did not bring | Refused | PRC-5.2 |
| 22d | `ornis` sends the backup helper a backup and a signing key of its own | Refused; nothing written | PRC-5.6 |
| 22e | The folder chosen is a link, the system disk, and a folder of secrets | `ORN_PRC_FOLDER_REFUSED` | PRC-5.2 |
| 22g | The folder chosen is `C:\PROGRA~1\Ornis`, `\\?\C:\Windows`, `\\server\share`, `\\.\pipe\x`, a network drive, and one that `ornis` made | `ORN_PRC_FOLDER_REFUSED`; no connection and no pipe opened | PRC-5.2 |
| 22j | On Windows, a folder of a second disk where every account may write, and one whose list names `ornis` | Made; `ORN_PRC_FOLDER_REFUSED` | PRC-5.2 |
| 22k | On Windows, a disk with exFAT for the backups, and the same for the seals | Made, after `folder.no-owners`; `ORN_PRC_FOLDER_REFUSED` with `error.folder-refused.next.no-owners` | PRC-5.2 |
| 22l | A disk with FAT32 on Windows; one with exFAT on Linux | `ORN_PRC_FOLDER_REFUSED`, with `error.folder-refused.next.fat32` and `error.folder-refused.next.no-owners` | PRC-5.2 |
| 22m | On Linux, a disk that the desktop mounted, and one that the configuration of the system mounts | `ORN_PRC_FOLDER_REFUSED` with `error.folder-refused.next.not-mounted-at-start`; made | PRC-5.2 |
| 22h | The new folder replaced by a link or a junction at each step while it is made | Refused, or given as it was made; no other folder changes its rights | PRC-5.2 |
| 22i | `ornis` asks again for a generated secret that exists | Refused; the file is the same | PRC-5.7 |
| 22n | `ornis` asks to renew the folder of the provider while it runs; the same with it stopped and no room on the disk; the updater ended by force at each step | Refused; nothing changes and the reason is shown; one whole folder is in use each time and no export is left | PRC-5.2 |
| 22f | `ornis` asks to write a secret in a path that no sheet declares | Refused | PRC-5.7 |
| 23 | `ornis` gives the updater a manifest signed with a key of its own, naming an old row | Refused | PRC-5.2 |
| 24 | `ornis` gives the updater a root without name constraints, or a range that is not private | Refused; nothing trusted, no rule written | PRC-5.2 |
| 25 | `ornis` asks the backup helper for the intermediate key | Only ciphertext leaves | PRC-5.6 |
| 26 | Power cut between installing a new `ornis` and its first probe | At boot the updater finishes or returns to the old one | PRC-5.5, UPG-1.7 |
| 27 | Server door: power cut while a service is held | The engine does not start its container | PRC-7.3 |
| 28 | Server door: a held service, then `start` and `compose up` by hand; a restart of the computer with nobody signed in | Never starts; every service up, in order | PRC-7.3, PRC-2.2 |
| 29 | Server door: a backup while the module serves, its check, and a migration with the module held | All pass; no container left | PRC-1.5 |
| 30 | An order in every door; one that never ends; one that prints 1 MB; a power cut during it | Done; `ORN_PRC_ORDER_FAILED` after 2 minutes and repeated; the same; no file left after the next start | PRC-1.6 |
| 31 | During an order, another user of the computer lists programs and folders; then the logs and a backup are searched | No person found | PRC-1.6 |
| 40 | The issuing helper stopped, started or restarted by `ornis`, on each system | Refused each time; leaves are still signed | PRC-5.2 |
| 41 | A module that starts processes without end, on each system | At its limit; the other services answer | PRC-6.2 |
