# Architecture of `ornis`

## Purpose

How the programs of `ornis` are divided from version 0.3.0, so that each part can be built, tested,
replaced and understood alone, for many years. It states the programs, the layers, the interfaces
between them, and what every part owes to security, reliability, speed and observation.

## Depends on

[`standards.md`](standards.md) (ENG), [`technology.md`](technology.md) (TEC),
[`testing.md`](testing.md) (TST), [`performance.md`](performance.md) (PRF),
[`../behavior/processes.md`](../behavior/processes.md) (PRC).

## ARC-1 Programs

- **ARC-1.1.** An installation runs these programs of `ornis`, each with one responsibility and the
  fewest rights that it needs:

| Program | Account | Does | Rules |
|---|---|---|---|
| `ornis` | Unprivileged | Decides: assistants, schedule, console, record, notices | PRC-1.2 |
| `ornis-updater` | Privileged | The closed list of PRC-5.2, and nothing else | PRC-5.2, PRC-5.5 |
| `ornis-backup-helper` | Privileged | Reads and writes the state and secrets of one service | PRC-5.6 |
| `ornis-issuing-helper` | Its own account | Signs leaves and writes challenge records | PRC-5.3 |
| `ornis-engine-helper` | Privileged, or that of the rootless engine; server door only | Calls the container engine, with a closed list | INS-4.7 |
| `ornis-pause-page` | That of Ceyx | Serves the page of a pause | NET-4.7 |
| `ornis-tray` | That of the person who uses the desktop | Shows the icon of a pause | PRC-3.1 |
| `ornis-service-host` | That of each service | Runs a module as a service and keeps its log | PRC-2.1, PRC-8.6 |

- **ARC-1.2.** A program with more rights than `ornis` never trusts it: it checks every request by
  itself, opens no network connection (except the issuing helper, only to the customer's DNS server
  for a challenge record, CFG-3), reads no text of a person, and holds at most 2 500 lines of
  its own code, tests, comments and blank lines not counted [Default], so that one person can review it whole. A test counts them.
- **ARC-1.3.** **Local calls.** The programs talk over a Unix socket or a Windows named pipe that
  only the two accounts can open, and the receiver also checks the account of the caller through
  the system. Only two also accept an administrator of the computer: the updater, for what PRC-5.2 gives to one, and the backup helper, for BKP-2.11. A message is one JSON object of at most 1 MiB with a `version`, valid against a
  JSON Schema kept beside the code of the receiver, because it is internal to `ornis`: both sides
  come from the same row, except during an upgrade. An unknown version, operation or field is refused.
  Content that is large travels as a stream after its message, with its length declared. One whose length is not known when it begins, as a backup,
  travels in either direction in pieces of at most 1 MiB, each after its own length, and a piece of length 0 ends it: a stream without that piece was cut, and nothing of it is used.
  A receiver whose work takes long says so to its caller at least every minute, so the caller waits as long as there is work and not when the other end is gone.
- **ARC-1.5.** **Calls between two rows.** From the start of an upgrade to its commit or its undo, each program of the new row accepts and speaks also the local
  calls of the row in service when the upgrade began, each version with its own schema. A row whose programs cannot do that does not name the
  earlier one in `upgrades_from`.
- **ARC-1.4.** **The caller checks too.** Before it sends anything, the caller checks through the
  system that the other end runs as the account of the program it means to call; otherwise it sends
  nothing and shows the severe notice `notice.local-call-taken`. On Windows the pipe is created as the first
  instance or the program does not start, it refuses remote clients, and the caller allows only
  identification, never impersonation. On Linux and macOS the socket is in a folder where only the
  account of the receiver writes.

## ARC-2 Layers

- **ARC-2.1.** The crates form these layers. A crate depends only on layers above its own in this
  table, and `architecture/crates.toml` lists every edge (ENG-1.4):

| Layer | Holds | May touch the system |
|---|---|---|
| Foundation | Clock, randomness, texts, codes, durable files | Only through its own interface |
| Rules | The decisions of one behavior file, as pure functions over typed values | No |
| Doors | One external thing each: the service manager, the firewall, the names, ACME, the identity provider, a container engine | Yes, one thing each |
| Tasks | Assistants: the ordered steps that join rules and doors, with journal and undo | Only through doors |
| Programs | Command line, HTTP server, start and stop | Only to join the parts |

- **ARC-2.2.** **A door is an interface plus its implementations.** Rules and tasks name only the
  interface. Each interface has one conformance suite, and every implementation, the test one
  included, passes the same suite. A new system, provider or engine is a new implementation, with no
  change in rules or tasks.
- **ARC-2.3.** **One task engine.** Every assistant (first start, backup, restore, upgrade,
  rotation, uninstall) is a list of steps, each with `check`, `apply`, `verify` and `undo`, run by
  the same engine, which alone writes the journal, the hold and the lock (PRC-7, ADM-7). A test
  interrupts each assistant after each step and proves that it is finished or undone.
- **ARC-2.4.** **No knowledge of a module in code.** What is particular to a module comes from its
  release sheet (PRI-1). A test runs every task with an invented module whose sheet differs from
  those published.
- **ARC-2.5.** What crosses a program, a disk or a version is a contract: a schema with a version,
  an example, and a test that the newest program reads what every published version wrote.

## ARC-3 Console

- **ARC-3.1.** The console is three parts: the logic in plain TypeScript, the screens in Svelte, and
  the client of the local HTTP interface, generated from its schema. A screen holds no rule.
- **ARC-3.2.** The HTTP interface is described by one OpenAPI 3.1 document, kept
  beside the code of the server, from which the types of
  both sides are checked. Everything the console does is an operation of that document, and the
  permission it needs is stated there; an operation without a permission fails CI.
- **ARC-3.3.** A long task answers at once with its identifier; its progress comes through
  server-sent events with the step, its text key and the time left (EXP-2.2). Closing the browser
  never stops a task, and opening the console again shows it.

## ARC-4 Quality in every part

- **ARC-4.1.** **Observation.** `ornis` and its helpers write their logs as DLV-7.4 asks of the
  modules. Each task and each request has an identifier, present in every line it causes, helpers
  included, and in the record. An error shows that identifier beside its code, so that a diagnostic
  report (ADM-2.4) finds its cause.
- **ARC-4.2.** **Speed is measured.** The numbers of PRF run in CI on every pull request that
  touches their part; one that is more than 10 % worse than `main` [Default] fails the check.
- **ARC-4.3.** **Attacked in CI.** Every input from outside a program has a fuzz target (TST-2):
  the local calls of ARC-1.3, the configuration, the manifest of a backup, the discovery document,
  mDNS messages and time-stamp answers. Every row of SEC-3 has a test that carries out the attack.
- **ARC-4.4.** **Faults on purpose.** The doors have a test implementation that fails, delays, fills
  the disk or cuts the power at a chosen call; every task runs against it.
- **ARC-4.5.** **Choices with evidence.** A new library, format or mechanism is chosen after
  comparing at least two alternatives by standard, maintenance, licence, security history, size and
  exit cost. The comparison is in `spec/decisions/`, and one interface (ARC-2.2) holds the choice, so
  that it can be replaced.

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | A process of another account opens the socket or the pipe of a helper | Refused | ARC-1.3 |
| 2 | A message with an unknown operation, field or version, or of 2 MiB | Refused; nothing done | ARC-1.3 |
| 3 | A rules crate that depends on a door | The architecture check fails | ARC-2.1 |
| 4 | Every implementation of a door, the test one included | The same suite passes | ARC-2.2 |
| 5 | Each assistant interrupted after each step | Finished or undone at the next start | ARC-2.3 |
| 6 | Tasks with an invented module | Pass with no change of code | ARC-2.4 |
| 7 | State written by every published version | Read by the newest | ARC-2.5 |
| 8 | An operation of the HTTP interface without a permission | CI fails | ARC-3.2 |
| 9 | Browser closed during a backup, console opened again | The task goes on and is shown | ARC-3.3 |
| 9b | Another account creates the pipe or the socket first | Nothing sent; severe notice | ARC-1.4 |
| 9c | An upgrade between two rows with different versions of the local calls: each new program with the old ones, and the old updater with the new `ornis`; after the commit, a call of the old version | Every call answered; refused | ARC-1.5 |
| 10 | A task that fails inside a helper | One identifier in the error, the log lines of both programs and the record | ARC-4.1 |
| 11 | A helper asked to open a network connection | Impossible by its unit or service rules; the capture shows none but the DNS server of the issuing helper | ARC-1.2 |
