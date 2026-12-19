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
- **PRC-1.2.** `ornis` is one more process, always on, with its console inside it, under its own
  unprivileged account. Target: less than 50 MB of private memory (PRF).
- **PRC-1.3.** In the office and server doors, if `ornis` stops, every service keeps working and
  the service manager starts `ornis` again. In the trial door, services stop with `ornis`.
- **PRC-1.4.** Persons who view or author dashboards install nothing: they use a browser.

## PRC-2 Who starts what

- **PRC-2.1.** **Office door:** the service manager of the system starts every service at boot and
  restarts it on failure: systemd on Linux, launchd on macOS, and on Windows the Service Control
  Manager through `ornis-service-host`, one instance per service, which runs the module in its own
  process group and job object and turns the stop request into the event of DLV-7.2.
- **PRC-2.2.** **Server door:** the container engine, as the Compose file states, with
  `commands.probe` as health check.
- **PRC-2.3.** **Trial door:** `ornis` starts them as child processes and stops them when it ends.
- **PRC-2.4.** Start order: bundled provider, Accipiter, Ceyx, Nucifraga, each after the previous
  `commands.probe` ends with 0; stop order is the opposite.
- **PRC-2.5.** `ornis` may start, stop and restart only the services of its installation: on
  Linux by a polkit rule limited to `ornis-*.service`, on Windows by the service permissions, in the
  server door through the engine (INS-4.3), on macOS through the updater (PRC-5).

## PRC-3 Pause

- **PRC-3.1.** Where Ornis runs on a person's own computer, a small agent of that person's session
  shows an icon beside the clock with "Pause Ornis" and "Resume". It acts only after the person is
  signed in as an administrator of the installation. Pausing stops every service in the order of
  PRC-2.4; the console stays reachable. Where the desktop shows no such icon, the console and a
  desktop launcher offer the same.

## PRC-4 Scheduled work

- **PRC-4.1.** Scheduled work (backups, the restore test, renewals, reviews) runs at the quiet hour
  the administrator chose (default 02:30 local time). On a day when that hour does not exist, it
  runs at the first minute after the change; when it happens twice, at the first.
- **PRC-4.2.** Work missed while the computer was off runs at the next start only if it does not
  pause anyone; a backup that pauses runs at the next quiet hour, and a notice says it was
  missed.
- **PRC-4.3.** Times shown to a person name their time zone.
- **PRC-4.4.** Lifetimes of links and locks use a monotonic clock. When the system clock moves
  more than 5 minutes from the time of the last trusted answer (a certificate, the table), `ornis`
  shows a severe notice.

## PRC-5 Privileges

- **PRC-5.1.** Programs live in versioned folders that only the updater can write. Service
  definitions point to a stable path.
- **PRC-5.2.** **Updater.** Phase 1 installs one small privileged service with a fixed interface:
  apply a row that `ornis` placed in its staging folder. It verifies every file again itself
  (INS-1.3), accepts only a row later than the current one and not withdrawn (UPG-1.1), applies
  it, and answers the result. It does nothing else [Maintainer, decision 36].
- **PRC-5.3.** **Issuing helper.** The intermediate key of the local authority and the key of the
  DNS permission are readable only by one helper account, which signs leaf certificates for the
  names of NET-4.1 and updates the challenge records, and nothing else.
- **PRC-5.4.** Linux units set `NoNewPrivileges`, `ProtectSystem=strict`, `ProtectHome`,
  `PrivateTmp`, and write access only to the declared state; on Windows, each service runs as a
  virtual service account and secrets have explicit, non-inherited permissions; on macOS, each
  runs as its own `_ornis-<service>` user with files of mode `0600` and folders `0700`.

## PRC-6 Memory limits

| Door and system | Mechanism |
|---|---|
| Office, Linux | systemd `MemoryMax` |
| Office, Windows | Job object of `ornis-service-host` |
| Office, macOS | None; a notice when use passes the limit |
| Server | The engine's memory limit (cgroup v2) |
| Trial | None |

## PRC-7 Interrupted tasks

- **PRC-7.1.** Every assistant writes a durable journal entry before each step.
- **PRC-7.2.** At start, before any service, `ornis` reads an unfinished journal and either finishes
  or undoes the task, as the journal allows, then shows the outcome in the console and records it
  (ADM-6).

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Kill `ornis` during a query from Ceyx, office door | Query completes; `ornis` restarted | PRC-1.3 |
| 2 | Windows: stop a service from the Service Control Manager | Clean stop within `stop_seconds`, exit 0 | PRC-2.1 |
| 3 | Boot | Services start in the order of PRC-2.4 | PRC-2.4 |
| 4 | `ornis` account tries to start a service of another program | Refused | PRC-2.5 |
| 5 | Pause from the icon without signing in | Refused | PRC-3.1 |
| 6 | Quiet hour 02:30 on the spring change day | Runs once, after the change | PRC-4.1 |
| 7 | Computer off at the quiet hour | Backup at the next quiet hour; notice | PRC-4.2 |
| 8 | Updater given an older row, or one with a wrong signature | Refused; nothing changed | PRC-5.2 |
| 9 | Every service account reads every secret file | Only its own | PRC-5.4 |
| 10 | Power cut during an upgrade | At start, finished or undone; outcome shown | PRC-7.2 |
| 11 | A service over its limit, Linux | Stopped and restarted | PRC-6 |
