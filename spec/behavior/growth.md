# Growing to several computers

## Purpose

An installation grows from one computer to several without reinstalling and without losing
anything (PRI-8). This file states the assistant and the principles of the topology. The topology
itself is specified at the start of version 0.5.0, from the published releases it needs (FLU-8.4).

## Depends on

[`backup.md`](backup.md) (BKP), [`experience.md`](experience.md) (EXP),
[`processes.md`](processes.md) (PRC-7).

## GRW-1 Assistant

- **GRW-1.1.** The administrator chooses "Add a computer", installs the package of `ornis` there,
  and gives the console the one-time link that the new computer shows.
- **GRW-1.2.** `ornis` checks space, connection and versions, and states anything missing with the
  exact step (EXP-1.3).
- **GRW-1.3.** It proposes a quiet hour, notifies every person, and one button confirms.
- **GRW-1.4.** At that hour: backup, a pause, the move with the published commands of each module,
  a check with `commands.verify_backup`, and reopening.
- **GRW-1.5.** If a step fails, everything returns to the previous state (EXP-3.3, PRC-7).
- **GRW-1.6.** The address does not change (NET-1.1).

## GRW-2 Topology principles

- **GRW-2.1.** One `ornis` per computer; one of them leads and holds the lock (ADM-7) and the
  console; the others only start, stop and report their local services.
- **GRW-2.2.** The computers talk only over mutually authenticated TLS with certificates of the
  installation's authority.
- **GRW-2.3.** A shared place that several replicas need (for Accipiter, object storage) is a
  prerequisite the assistant checks; `ornis` does not provide one [To verify at 0.5.0].
- **GRW-2.4.** A backup instant spans every computer (BKP-1.4).

## Test cases

| # | Case | Expected | Rule |
|---|---|---|---|
| 1 | Second computer without enough space | Stated with the step; nothing changed | GRW-1.2 |
| 2 | Move fails at the check | Previous state back | GRW-1.5 |
| 3 | After growing | Same address; every passkey works | GRW-1.6 |
| 4 | A computer without a certificate of the installation | Refused | GRW-2.2 |
