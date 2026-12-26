# Delivery contract C6: configuration, running, state, backup, upgrade, identity and advisories

## Purpose

What a module's programs MUST do once installed, so that `ornis` can configure, start, stop,
watch, back up, restore and upgrade every module the same way, with no knowledge of a module
beyond its release sheet and its published configuration reference.

## Depends on

[`contract.md`](contract.md), [`release-sheet.md`](release-sheet.md),
[`../02-principles.md`](../02-principles.md) (PRI-5, PRI-6, PRI-7, PRI-8).

## DLV-6 Configuration

- **DLV-6.1.** A module that needs configuration reads it from one TOML 1.0 file, whose path is
  given on the command line (`{configuration}`, DLV-5.6). It MUST be able to run with that file
  alone: no environment variable is required. The file MAY name other files the module reads
  (for Mergus, the files of its project beside it); every directory holding them is a place of
  `state[]` (DLV-9), so that `ornis` backs it up and moves it, and `ornis` writes in it nothing
  but the keys of DLV-6.6.
- **DLV-6.2.** The module publishes the description of every key, its type, its default and its
  limits, at the address of `configuration.reference`. It MAY also ship a JSON Schema of the file
  in the archive (`configuration.schema`).
- **DLV-6.3.** An unknown key or an invalid value MUST prevent the start and fail the
  configuration check.
- **DLV-6.4.** A secret is never written as a value in the file: the file holds a reference, and
  a secret written as a value is refused. Every module MUST accept at least one reference form
  that reads the secret from a file, whose path or directory is written in the configuration.
  `ornis` writes secrets only into such files, readable only by the system user that runs the
  module. A secret that lives only in an environment variable or in the keychain of
  the operating system cannot be backed up or moved with the installation, so those forms are
  never the only ones.
- **DLV-6.5.** The configuration check (`commands.check_configuration`) reads the file and the
  secret files, checks them and ends without starting the service and without writing any state.
  It exits 0 when the configuration is valid and with a documented non-zero code otherwise
  (DLV-7.6). Each finding names the key; none shows the value of a secret (PRI-6).
- **DLV-6.6.** **Bindings.** The sheet names, in `configuration.bindings`, every key through
  which `ornis` sets what an installation decides: where the service listens and the address
  persons and modules use to reach it, its certificate, the authorities it trusts, its issuers
  and the keys inside each issuer entry, the mapping of groups to its roles, the secrets
  generated at installation, the addresses of the other modules it talks to, and its language.
  `ornis` writes only those keys and the keys of `state[]`; it holds no other knowledge of a
  module's configuration (PRI-1). A module that cannot take one of them states `null`, and the
  installation does without it. Every other key keeps the module's default, so every other key
  MUST have one with which the module starts: a file that holds only the bindings and the keys
  of `state[]` passes the configuration check (DLV-6.5). A choice of the company that is not a
  binding, such as a time zone or a retention, keeps that default in C6 1.0; `ornis` neither
  asks for it nor writes it.
- **DLV-6.7.** **What `ornis` writes in each binding.**
  1. `public_url`: the `https` base address of the service, as the installation names it (NET).
  2. `issuer_keys`: keys relative to each entry of the issuers array: the client identifier and
     the client secret (a secret reference, DLV-6.4) that `ornis` registered with the provider;
     the claim that carries groups (DLV-12.3); and the scope ceiling, a list of scope names
     (ACS-1.4).
  3. `role_mapping`: a table from the name of a group to one name of `role_mapping.roles`, the
     roles the module publishes (ACS-1.4).
  4. `generated_secrets`: for each key, a secret reference to a file of `bytes` random bytes,
     hexadecimal, that `ornis` generates once at installation, keeps with the other secrets and
     never shows (DLV-6.4, PRI-5).
  5. `peers`: for each module named, the `https` base address of that module in the
     installation. Anything else a module needs to talk to another, such as a credential, is an
     issuer client or a generated secret.
  6. `tls_certificate`, `tls_key` and the `configuration_key` of each place of `state[]`: a TOML
     string holding the absolute path of the file or the directory, never a `file://` address
     and never a secret reference. The key file of `tls_key` is readable only by the system user
     that runs the module, like the files of DLV-6.4.

- **DLV-6.8.** **Optional bindings of C6 1.1.** A module MAY declare them; without one, the installation does
  what is stated here, and says so.
  1. `issuer_keys.scope_claim`: the key inside each issuer entry with the name of the claim that carries the
     scopes of a person, one string of scope names separated by spaces, read in place of `scope`. `ornis` writes the name of its
     claim (ACS-1.8). Without it, the scope ceiling of the bundled issuer is that of Reader.
  2. `peer_places[]`: for each, `module`, the `place` of that module (a `state[].name` of its sheet) and the `key`
     where this module takes its location, for example where Accipiter reads what Mergus publishes. `ornis` writes in it the same
     location that it gives to the owner of the place, as DLV-6.7 item 6 does, and gives this module
     the right to read it and never to write. Without it, the person configures it by hand.
  3. `loopback_http`: `true` when the service, while its listen address is a loopback one, accepts
     `http://localhost:<port>` as its public address and as the issuer, outside any development mode, with
     names of cookies that contain its port. On any other listen address it refuses both. Without it, the trial door does not include the module.

- **DLV-6.9.** **Optional bindings of C6 1.2.** As in DLV-6.8, without one the installation does what is stated here, and says so.
  1. `outside_place`: the key of a folder outside the computer where the module keeps the copy of its seals. `ornis` writes an absolute
     path, as DLV-6.7 item 6 does, to a folder that only this module writes (BKP-4.5). The module only adds files, and names none that begins with
     `ornis-` (DLV-10.10). Without it, the console says that the module has no outside copy.
  2. `network_proxy`: the key of the proxy, an `https` address without user or password (CFG-3.2). The module uses it for every connection
     that leaves the installation, and never for another module, the bundled provider or a loopback address. Without it, the module does not go out where a proxy is the only way.
  3. `chosen_addresses`: `true` when the module connects to addresses outside that an administrator chooses, for example an AI model.
     The console offers the list of NET-5.8 only for such a module.
  4. `issuer_keys.machine_client_id` and `.machine_client_secret`, both or none: the client with which the module works without a person
     (IDP-7.9). Without them it has no such client.
  5. `issuer_keys.change_client_id` and `.change_client_secret`, both or none: the client with which the module acts for a person to
     change something, apart from `client_id`, with which it reads.
  6. `issuer_keys.machine_clients` and `.agent_clients`: in the module that is called, the keys of the lists of client identifiers that it
     takes as work without a person and as agents that act for one. `ornis` writes in the first the clients of item 4, and in the second those of item 5 with their
     `client_id`, of every installed module whose `accepts` names this one. Without the lists, those clients are not made.
- **DLV-6.10.** **Secrets that a person enters in the module.** From C6 1.3, a module that asks a person for a secret, as the password of a source, MAY declare
  `configuration.bindings.own_secrets`: the key that takes the absolute path of a folder, as DLV-6.7 item 6 writes one. Only the account of the module opens that folder.
  1. The module keeps each secret in one file of at most 64 KiB, whose name has 1 to 128 letters, digits, `-` and `_` and tells no secret. It writes the file whole
     beside the old one, and then puts it in its place. It makes no folder and no link there.
  2. This folder is not a place of `state[]` and is the one exception to DLV-9.2. The module never puts it in its own backup, nor asks for it in `verify_backup`.
  3. `ornis` keeps the folder with the other secrets, copies it only encrypted (SEC-2.3), and restores and moves it with the installation. It never reads what a file means, shows none,
     and "Rotate keys" changes none, because they are of the sources and not of the installation.
  4. Without this key, a secret entered in the module is not in the backups, and the console says so.
- **DLV-6.11.** **A configuration of two.** When the directory of the configuration is a place of the module (DLV-9.6), the file is of both. `ornis` writes in it only the keys of
  DLV-6.6, while the module is stopped (not one that is still ending, nor one that the system starts again by itself), and leaves every other key, comment and line as it was, byte for byte. When its keys already have their values it writes nothing. The module never
  changes those keys; one that it changed gets its value again at the next writing. The module can put there whatever it wants, so `ornis` follows no link and reads at most
  1 MiB; a file that is not valid TOML is left as it is, and the task stops with the finding of the configuration check (DLV-6.5).

## DLV-7 Start, stop and logs

- **DLV-7.1.** A service starts with `commands.start` and runs in the foreground until it is
  told to stop: it does not detach, fork into the background or write a process identifier file.
  The system service manager that `ornis` configures supervises it.
- **DLV-7.2.** The stop signal is `SIGTERM` on Linux and macOS, and the console control event
  `CTRL_BREAK_EVENT` on Windows. On Windows `ornis` starts each service in its own process group
  and sends that event to it. [Verified: Ceyx `ADM-7.14` accepts both, 2026-12-19]
- **DLV-7.3.** On the stop signal a service stops accepting new work, ends or cancels the work in
  progress, leaves its durable state consistent and exits with code 0 within `stop_seconds`.
- **DLV-7.4.** Logs are JSON Lines, UTF-8: one object per line with at least `timestamp`
  (RFC 3339, UTC), `level` (`error`, `warn`, `info`, `debug` or `trace`) and `message`. A
  service writes them to standard output. A tool writes them to standard error, because its
  standard output carries its result; every line a tool writes there is a log line, a usage
  message included. A service MAY also write a second stream of JSON Lines to
  standard error; `ornis` keeps both.
- **DLV-7.5.** No log line holds a secret, an access token or a business value (PRI-6).
- **DLV-7.6.** Every exit code of the main program is listed in `exit_codes`. Code 0 means
  success.
- **DLV-7.7.** `commands.version` prints the module name and its version and ends with code 0,
  without reading any configuration.
- **DLV-7.8.** No program needs administrator rights. A service listens on an address and port
  written in its configuration.
- **DLV-7.9.** **Orders to a running service.** From C6 1.2, a service MAY declare these commands. Each reaches the running service by a
  way that only the account of the module can use, never by a port, and fails when it does not run.

| Command | What it does | Standard output |
|---|---|---|
| `end_sessions` | Ends every session of the persons in `{file}`, and what they left working by itself | Nothing |
| `remove_persons` | The same, and removes what the module keeps only for them | Nothing |
| `apply_aliases`, `undo_aliases` | Joins each old identity to the new one; takes that back. Both or none | Nothing |
| `count_private_loss` | Counts the persons who would lose private content if the identity provider changed today | One whole number |
| `first_administrator_link` | Makes the link with which the first administrator registers in the module: one use, 10 minutes at most, and a fresh sign-in with the role of administrator in the module | The link |

  1. It exits 0 only when everything it was asked is done and kept. Otherwise it exits with a listed code, and what it did stays.
  2. Repeating an order does no harm: a person unknown, removed or already joined counts as done.
  3. The module records each order, with the persons, and names no person in its log or its output.
  4. `first_administrator_link` gives nothing once an administrator has registered. The link begins with the `public_url` of the module and carries its secret
     in the fragment.
- **DLV-7.10.** **The persons of an order** are in `{file}`, valid against `contracts/schemas/persons-1.schema.json`, and never in an
  argument, which other users of the computer can read. A person is always `issuer` and `subject`, compared byte for byte, never a name or a mail.
  The module refuses a file whose `order` is not that of the command, reads it once and does not copy it.

## DLV-8 Health addresses (services)

- **DLV-8.1.** `GET /healthz` on the service's HTTP listener answers 200 while the process is
  alive. It checks no dependency.
- **DLV-8.2.** `GET /readyz` answers 200 when the service is ready to serve requests, and 503
  otherwise.
- **DLV-8.3.** Both need no authentication, and their answers reveal no version, name, address
  or state beyond the status code.
- **DLV-8.4.** `commands.probe` asks the service's own `/readyz` and ends with 0 when it
  answers 200 and with 1 otherwise, within 5 seconds. It needs nothing outside the archive or the
  image, so a container engine can use it as its health check.

## DLV-9 Declared state

- **DLV-9.1.** The sheet lists in `state` every place where the module writes, each with the
  configuration key that sets it. A place is a local directory or an object store location.
- **DLV-9.2.** The module MUST NOT write anywhere else, except temporary files in the system's
  temporary directory, which it deletes itself. It never writes into the directory where its
  programs are installed.
- **DLV-9.3.** A place with the role `cache` or `temporary` MAY be emptied while the module is
  stopped without losing anything: the module rebuilds what it needs. Only `durable` places are
  backed up.
- **DLV-9.4.** **One machine is enough.** With every place configured as a local directory, one
  instance of the module MUST run complete on one machine, with no other server than the
  identity provider and the other modules of the platform. A place MAY also be an object store;
  that is never the only choice (PRI-7, PRI-8).
- **DLV-9.5.** A module that offers both kinds of place documents how an installation passes
  from local directories to an object store without losing anything (PRI-8).

- **DLV-9.6.** **The directory of the configuration.** A module whose configuration file names
  files beside it (DLV-6.1) MAY declare that directory as a place whose `configuration_key` is
  `null`: the directory that holds `{configuration}`. At most one place has `null`, and its
  `places` is `["directory"]` only; otherwise the sheet is invalid (`ORN_DLV_SHEET_INVALID`).
  `ornis` backs it up and moves it like any other place.

## DLV-10 Backup and restore

- **DLV-10.1.** A module with a `durable` place declares one backup method:

| `backup.method` | Meaning |
|---|---|
| `none` | The module has no durable place |
| `commands` | `commands.backup` writes a consistent backup into the directory `{destination}`, as one file or several, in the state of the service that DLV-10.8 gives; `commands.restore` restores it from the directory `{source}` while the module is stopped |
| `stopped_copy` | `ornis` stops the module, copies every `durable` place and starts it again; restoring is copying back while stopped |

- **DLV-10.2.** Restoring a backup with the same version of the module gives the same state: the
  module then answers as it did when the backup was made (PRI-8).
- **DLV-10.3.** A backup made on one platform restores on any other platform of the list. Moving
  from a computer to a server uses exactly this.
- **DLV-10.4.** A backup holds no secret. Secrets live in the files of DLV-6.4, which `ornis`
  keeps and backs up apart, encrypted.
- **DLV-10.5.** A backup is restored with the version that made it. A later version reads it only
  through the upgrade of DLV-11.
- **DLV-10.6.** `commands.verify_backup` checks a backup at `{source}`: every part present,
  every checksum right, and the module's own integrity checks (for Accipiter, its audit chain).
  It starts no listener, opens no network connection and writes nothing outside the temporary
  directory; it ends with 0 when the backup is good and with a listed exit code otherwise.
- **DLV-10.7.** **Layout of a stopped copy.** With `stopped_copy`, the copy `ornis` makes, and
  the `{source}` that `commands.verify_backup` receives, hold one directory per `durable` place,
  named exactly its `state[].name`, with the content of the place at its root. Restoring copies
  each directory back to its place while the module is stopped.
- **DLV-10.8.** **When the backup command works.** From C6 1.1, a sheet with `backup.method` `commands` MAY have `backup.while`:
  `running`, only while the service runs; `stopped`, only while it is stopped; `both`. Without it, `ornis` takes `stopped`. The command
  uses only the configuration and the places of the module, never a connection to its service: in a container it has no network (PRC-1.5).
- **DLV-10.9.** **Reading only after a restore.** From C6 1.2, a service whose state was put back by a restore or by the undo of an upgrade MAY
  start reading only, until an administrator signs in the module that it may go on. Then `backup.signature_path` is the path of that page under
  `public_url`. Meanwhile `/readyz` answers 200, every question has the answer of DLV-10.2, and a change is refused with a
  reason that a person understands. DLV-8.3 holds: no health address says it.
  1. Two things may differ from DLV-10.2 meanwhile, for security: the module MAY ask each person again for a permission to act for them, because the copy
     can hold one that was withdrawn later; and, when its outside copy (`outside_place`) is configured and cannot be read, it MAY stay closed to everybody but
     administrators, because it does not know who was removed since. Its documentation says which it does, and the module says it to the person.
  2. Neither closes the page of `backup.signature_path` nor changes `/readyz`: `ornis` would take it for a failed restore. There an administrator can always go on
     without the outside copy, after reading that persons removed since the backup may have access again; the module records it.
- **DLV-10.10.** **The note of a state put back.** In a folder of `outside_place`, `ornis` writes one file for each undo of an upgrade and each
  restore, `ornis-<event>-<YYYYMMDDTHHMMSSZ>.json`, valid against `contracts/schemas/state-note-1.schema.json`:

| Field | Meaning |
|---|---|
| `format` | `1.0` |
| `event` | `upgrade_undone` or `restore` |
| `module` | The module of the folder |
| `state_of` | The instant of the state that was put back: the pause of the upgrade, or the backup |
| `written_at` | When `ornis` wrote it; the instant of the name |
| `replaced_version`, `version` | The version of the module before and after; the first is `null` when there was none |
| `decided_by` | `administrator` or `ornis`, never a person |
| `record` | The SHA-256 of the entry of the record of `ornis` (ADM-6.2), which says who |

  The note explains and proves nothing, because whoever can write there can write one. A module shows it beside the gap that it found, and never lets it stand
  for the signature of DLV-10.9 or make a gap less severe.
- **DLV-10.11.** **Work made with the module alone.** From C6 1.3, a module that a person can also use without `ornis` MAY declare
  `commands.describe_import` and `commands.import`, both or none, so that whoever used it alone brings that work to an installation. `{archive}` is the file that
  the module alone made, and `{key_file}` the file with the key that opens it. They are not a restore: `ornis` never made that file and does not read it.
  1. Both run while the module is stopped, with its account, no network and nothing but `{configuration}`, the two files, the places of the module and the system's
     temporary directory, which they empty of theirs. Neither runs code that the archive brings.
  2. `describe_import` changes nothing. It prints one JSON object valid against `contracts/schemas/import-report-1.schema.json` and exits 0 also when the report has
     problems that block; with a key that does not open the file, or a file that it cannot read, it prints nothing and exits with a listed code.
  3. `import` prints nothing on standard output. It exits 0 only when everything is in its place and checked. It refuses with a listed code, and changes nothing, when
     the report would have a problem that blocks. The module alone says whether its state is empty; one that is not is such a problem, and nothing is ever mixed.
  4. It prepares everything aside and puts it in its place at the end. Run again after an interruption with the same file, it completes. After any other end than 0
     the module starts as it did before. `{archive}` is never changed.
  5. An archive made by a newer version than the module is a problem that blocks. An older one is brought to the state of the module by `import` itself, from each version that
     the documentation of the module names.
  6. The configuration that `ornis` wrote stays: every place, address, port and reference to a secret keeps the value of `{configuration}`, and the report names each value
     of the archive that is not taken. What the archive needs and does not hold, as a place outside of it, is a problem that blocks, with its name.
  7. What arrives is paused: until a person turns it on in the module, it starts no work by itself and connects to no source. Before that, the module asks there for the
     secrets that are missing and tells the person to stop the work of the installation that it comes from.
  8. The key is the only line of `{key_file}`, which only the account of the module reads. The module reads it once, does not copy it, and shows it nowhere, in no
     error either. `ornis` deletes the file when the command ends, however it ends, and keeps no key.

## DLV-11 Upgrade

- **DLV-11.1.** A release MUST read, without losing anything, the state written by every release
  of the previous minor version and of its own minor version (for `0.x`, the previous `0.y`).
  `upgrade.reads_state_from` covers at least those.
- **DLV-11.2.** A migration of the state is either automatic at start, or run by
  `commands.migrate`. It can be run again after an interruption and then completes; running it
  on state already migrated changes nothing.
- **DLV-11.3.** `upgrade.downgrade` says whether the previous version reads the state this one
  writes (`supported`) or whether going back requires restoring the backup made before upgrading
  (`restore_only`). `ornis` always backs up before upgrading.
- **DLV-11.4.** A configuration file valid for the previous minor version stays valid, except for
  the keys listed in `upgrade.configuration_changes`, each with what replaces it.

## DLV-12 Identity

- **DLV-12.1.** A module that serves persons uses identity only through OpenID Connect: no
  account, password or credential of a person is stored by the module (PRI-4). The public key of a passkey with which a person approves an
  action inside a module, and never enters, is not such a credential. This rule is about the module as `ornis` installs it: a mode without a provider, which
  a module offers for its use alone, is never written by `ornis`.
- **DLV-12.2.** **One declaration format in every service.** Issuers are declared in the array of
  tables `identity.issuers` of the configuration file. Each entry has at least `id`, a short name
  unique in the file, and `issuer`, the exact issuer identifier, an `https` URL, except in DLV-6.8 item 3. A module MAY add
  keys of its own to an entry.
- **DLV-12.3.** The module uses only OpenID Connect Discovery, the issuer's published keys and
  standard claims. The claim that carries roles or groups is a configuration key. No feature of a
  particular provider is required.
- **DLV-12.4.** A service MUST accept one entry and SHOULD accept several. Announced: accepting
  several is required in C6 2.0 (DLV-1.4), so that one installation can serve people of two
  organizations, each with its own provider.

## DLV-13 Security advisories

- **DLV-13.1.** Every security fault of a module is published as a security advisory of the
  module's GitHub repository, with the affected versions, the fixed versions and a severity as a
  CVSS vector. The address is `advisories` in the sheet.
- **DLV-13.2.** The advisory is published no later than the release that fixes the fault. Before
  publication, the module's specification author tells the maintainer, who tells `ornis`, so that
  `ornis` can prepare its own release within its commitment for security fixes.
- **DLV-13.3.** The release that fixes a fault lists the advisory identifier in
  `fixes_advisories`.

## Test cases

These cases are run by `ornis` on every required platform when it admits a release (CMP-3).

| # | Case | Expected result | Rule |
|---|---|---|---|
| 1 | A configuration file with an unknown key | The check exits non-zero and names the key | DLV-6.3, DLV-6.5 |
| 2 | A secret written as a value | Refused; the value appears in no output | DLV-6.4 |
| 3 | The configuration check on a valid file | Exit 0; no state place is created or changed | DLV-6.5 |
| 4 | A service started, then sent the stop signal | Exit 0 within `stop_seconds` | DLV-7.2, DLV-7.3 |
| 5 | Every line a service writes during start, a request and stop | A JSON object with `timestamp`, `level`, `message` | DLV-7.4 |
| 6 | `commands.version` without a configuration file | Prints the module and version; exit 0 | DLV-7.7 |
| 7 | `/healthz` and `/readyz` during start-up and after | 200 and 503, then 200 and 200; no body field names a version | DLV-8 |
| 8 | A full run of the module's example, with the program directory read-only | Nothing written outside the declared places and the temporary directory | DLV-9.2 |
| 9 | Back up, change the state, restore, compare | The module answers as at backup time | DLV-10.2 |
| 10 | Back up on `windows-x86-64`, restore on `linux-x86-64` | Same answers | DLV-10.3 |
| 11 | Search every backup for the secrets written by `ornis` | None found | DLV-10.4 |
| 12 | Install the previous minor version, use it, upgrade | Nothing lost; the same answers | DLV-11.1 |
| 13 | Interrupt a migration, run it again | It completes; a third run changes nothing | DLV-11.2 |
| 14 | The previous minor version's configuration on the new version | Valid, except the keys listed | DLV-11.4 |
| 15 | Change the issuer from one provider to another in the configuration | Works with no other change | DLV-12.2, DLV-12.3 |
| 15b | Accipiter with `scope_claim`, and a token whose `scope` holds more than the claim | Only the scopes of the claim | DLV-6.8 |
| 15c | A place of Mergus read through `peer_places` | Read; a write by the reader is refused by the system | DLV-6.8 |
| 15d | `http://localhost` with `loopback_http`, on loopback and on another address | Starts; `commands.check_configuration` refuses it | DLV-6.8 |
| 15e | `commands.backup` with `backup.while` `running`, `stopped` and `both`, each in the states it names and without a network | A backup that `commands.verify_backup` accepts | DLV-10.8 |
| 15f | `outside_place` set, and the module run for one seal | One more file in the folder; none changed | DLV-6.9 |
| 15g | `network_proxy` set to a proxy of the test, with another module and an address outside called | Only the second passes by the proxy | DLV-6.9 |
| 15h | A caller in `machine_clients`, one in `agent_clients` and one in neither, with good tokens | Each taken as its list says; the third as neither | DLV-6.9 |
| 15p | A file of the module beside the bindings, with its own keys, tables, comments and blank lines; then another address, and then the same values again | Only the value of that key changes, byte by byte; the second time the file is not written | DLV-6.11 |
| 15q | In that folder, `{configuration}` as a link to a file of the system, a file of 2 MiB, one that is not TOML, and one where the module changed a key of `ornis` | Refused and nothing followed nor changed, three times; the value is put back | DLV-6.11 |
| 15s | The same change while the module is ending, and after a failure from which the system starts it again | Not written, and the task says that the module runs | DLV-6.11 |
| 15r | A secret entered in a module with `own_secrets`; then a backup, a restore on another computer, and a search of the backup of the module for its value | It works there without entering it again; not found | DLV-6.10 |
| 15i | Each order of DLV-7.9 twice; with an unknown person; with the service stopped; with the file of another order | 0 both times; 0; another listed code; another listed code and nothing changed | DLV-7.9, DLV-7.10 |
| 15j | `end_sessions` for a person with an open session, and the next request of that session | Refused | DLV-7.9 |
| 15k | Arguments, logs and output of every order searched for the subject, the issuer and the secret of the link | None found, but the link on standard output | DLV-7.9, DLV-7.10 |
| 15l | `first_administrator_link` with an administrator already registered | Another listed code; no link | DLV-7.9 |
| 15m | A restore of a module with `backup.signature_path`: a question that needs no permission asked again, a change, then the signature | `/readyz` 200 throughout; answered; refused; accepted after it | DLV-10.9 |
| 15o | The same with the outside folder unreadable, in a module that closes: a person, an administrator, `/readyz`, then "go on without it" | Refused with the reason; the page opens; 200; everybody enters, and the record says it | DLV-10.9 |
| 15n | A gap with a note of DLV-10.10, true, altered, or for another module | The gap is shown and the signature asked for each time | DLV-10.10 |
| 16 | Every place set to a local directory, no object store reachable | The module's example runs complete | DLV-9.4 |

## Open verification

- DLV-7.2: Accipiter states no stop signal for Windows; its request asks. [To verify]
- DLV-6.4, state on 2026-12-19: Accipiter reads `secret:<name>` from a secrets directory
  (OPS-4.1) and Ceyx reads `{ file = "<path>" }` (Ceyx `CFG-1.4`): both meet the rule. Mergus resolves
  `secret:<name>` from an environment variable or the keychain of the operating system
  (MG-REQ-1001) and has no file form: its request asks for one, because a secret kept in a
  keychain does not travel with a backup (PRI-8). [Verified: the three specifications]
