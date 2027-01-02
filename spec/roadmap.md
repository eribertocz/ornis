# Roadmap

## Purpose

The order in which the duties of `ornis` are specified and implemented, what each version needs
from its neighbors, and how the specification author keeps that knowledge current.

## RDM-1 Order

Neighbors (RDM-2.1) are named with the version each `ornis` version needs. The table is checked
against the neighbors' published releases at the start of each version (RDM-2.3).

| Version | Content | Needs from neighbors |
|---|---|---|
| 0.1.0 | Delivery contract C6 published, the delivery check `ornis-delivery` (DLV-14), the compatibility table (CMP), CI of this repository, the release of `ornis` as C6 requires. Implementation ended on 2026-12-20, target 2026-12-20, without a freeze day (RDM-4.12) [Maintainer, decisions 42, 48, 54] | Accipiter 0.4.0 |
| 0.1.1 | Patch (RDM-4.6): Menura's release workflow recorded in CMP-6, so that `ornis-delivery` accepts its signatures. Target 2026-12-21 [Maintainer, decision 55] | None |
| 0.2.0 | Practical test of the bundled identity provider and of the local certificate authority, started at the same time as 0.1.0; ends with the report of RDM-3.4. Target 2026-12-25, moved up by RDM-4.12 [Maintainer, decisions 49, 54] | None |
| 0.2.1 | Patch (RDM-4.6): on Windows, the names of the practical test are published by the own responder, so that the devices find them, and `start` says why it cannot go on (ports, names, network). The devices are tested with this version [Maintainer, decision 56] | None |
| 0.2.2 | Patch (RDM-4.6): `ornis-delivery` refuses images and archives that two programs read in two ways, by links, whiteouts or their envelope (DLV-3.8 to DLV-3.11), within limits of time and memory (DLV-14.11). By exception to RDM-4.6 it also knows C6 1.1, whose fields are optional: the modules that 0.3.0 waits for can only declare them once a published check accepts them. No target date: it ships when its issue is merged [decision 68] | None |
| 0.2.3 | Patch (RDM-4.6): Nucifraga's release workflow recorded in CMP-6, so that `ornis-delivery` accepts its signatures. It knows C6 1.1, as 0.2.2 does. No target date: it ships when its issue is merged, before 0.3.0 [decision 88] | None |
| 0.3.0 | The office door on Windows and Linux (the trial door comes in the first row that meets INS-2.2); installation on one computer: first start, bundled provider, certificates, backups, rescue; the installation console; then the pilot of RDM-3.5. The chain of the published programs (XMC-3) [decisions 82 to 84]. No target date yet (RDM-4.13), after Ceyx 0.5.0; then the pilot, whose dates are set with it [Maintainer, decision 59] | Ceyx 0.5.0, the first that shows a figure; the first Mergus from 0.10.0; the first Accipiter from 0.9.0 that reads the manifest which this Mergus writes; the Menura program that this Mergus accepts. Each declares C6 1.1 (DLV-1.11) |
| 0.4.0 | Upgrade with rollback, cross-module conformance C2, the server door (containers), and `ornis-delivery` reading C6 1.2 [decision 69], in a pre-release first (DLV-1.11). Target 2027-01-04 [Maintainer, decision 49] | A C6 release of every module installed |
| 0.5.0 | Growth to several computers, moving, change of identity provider; starts only after the pilot report (RDM-3.5). Target 2027-01-28, after Accipiter 0.12.0 [Maintainer, decision 49] Also the check of C6 1.3 [decision 70]. Every tool that only tests has its SHA-256 in the repository (CIN-1.4) [decision 87]. **Work made with Mergus alone** comes to an installation whose Mergus is empty [decision 85]: `ornis` stops it, keeps a copy, gives the file to its commands of DLV-10.11, shows what they answer, and leaves all as it was when something fails; Mergus does the rest. At the end it says that the model still has to be put in use and the permissions given. | Accipiter 0.12.0 (move from a local directory to object storage); the alias requests to Accipiter and Ceyx; Mergus 0.12, whose sheet declares C6 1.3 in its first version after the check that knows it |
| 0.6.0 | Day-to-day administration as a piece hosted inside Ceyx, with lasting notices. Target 2027-03-05, after Ceyx 0.17.0 [Maintainer, decision 49] Also what C6 1.3 brings to the console: guests of Ceyx, reading by program, only reading for all the platform, and the events of `ornis` [decision 70]. **Groups of the company**, beside those of the roles; they give no role and no entry, and what data each one sees is of Ceyx and Accipiter [Maintainer, 2026-12-25]: with the bundled provider, a preparation makes empty groups with fixed codes, 1,000 free ones [Default], and an administrator gives one a name, renames it, removes it and puts persons in it. `ornis` keeps the name, a removed code is never used again, and more are added without installing again. With the provider of a company, whose groups are made there, an administrator adds one to the list by hand, with its code and its name. Ceyx receives the whole list, with a number that only grows and the state of each group, by C6 1.3; a person who leaves a group can have its sessions ended at once by C6 1.2 (OPEN-2). "People and roles" says, when a person joins another group, what that can change in the data it sees, by the rules that the Menura of the row has then: today those of the model, and a document of permissions only if Menura makes it, which has no date. Ceyx accepted the list, as an order to its running service from its 0.17.0, and ends sessions from its 0.15.0 (eribertocz/ceyx#614). After a restore of `ornis` its number is still above every one sent, and no code that was free in the backup is given. **To be confirmed:** a trial with the program of Ceyx. The evidence is in #342. | Ceyx 0.16.0 (host); the Ceyx requests for lasting notices and "People and roles" |
| Not numbered | Nucifraga in the installation: its clients, roles, adding it to an installation that exists, and what [`requests/nucifraga.md`](requests/nucifraga.md) accepts. The maintainer gives it a number and a date once Nucifraga has published a release that needs it; C6 1.2 is specified; the rules that use it (PRC-1.6, BKP-4.5, BKP-4.6, BKP-5.9, BKP-5.10, IDP-6.6, IDP-7.9, IDP-8.7, NET-5.8) come here | Nucifraga 0.3.0 |
| 1.0.0 | The required platforms of INS-1.7, guides in Spanish and English, tests with non-technical people, the security-fix commitment active. Target 2027-03-10 [Maintainer, decision 49] | Every neighbor at the version of its row of the compatibility table |
| 1.1.0 | Administering by program with the proof of a person, signals in the console, the story of an act, the rehearsal of an upgrade, and the tests of the common events ([`requests/nucifraga.md`](requests/nucifraga.md)). No date [decision 70] | Ceyx 0.20.0; the format of the proof, in Nucifraga 0.5.0; C6 1.3 in every module |
| 1.2.0 | The twin of an installation where persons enter. No date [decision 70] | None |
| After 1.0.0 | Starter content by type of business | Content of `modelo-semantico` |

- **RDM-1.1.** C6 1.0 is sent to the modules as soon as the maintainer approves it, so that the
  modules adopt it while `ornis` builds its check.
- **RDM-1.2.** Until 0.6.0, the day-to-day administration is shown by the installation console
  of `ornis` at its own address, for the administrator only.
- **RDM-1.3.** **Nucifraga is never left behind.** The row "Not numbered" gets its number, its order and its date from the
  maintainer when Nucifraga publishes its 0.2.0, or when the issues of `ornis` 1.0.0 are to be created, whichever comes first: 1.0.0 is not prepared
  while the row has no number. The specification author proposes them, with its issues. Until then every opening and closing of a version reads this row and
  the published roadmap of Nucifraga, and the hand-over says where both stand. An issue of a request of Nucifraga is closed only when the version that
  brings it is released [Maintainer].

## RDM-2 Neighbors

- **RDM-2.1.** **Neighbors** are the modules this repository depends on directly: Mergus, Menura,
  Accipiter, Ceyx and Nucifraga. Each version of `ornis` names, in RDM-1, the exact version of
  each neighbor it needs.
- **RDM-2.2.** **Session start.** At the start of every specification session, before any other
  work, the specification author reads the last release, its release notes and the roadmap of
  every neighbor, and writes in `.claude/handoff.md`, with the date: the last release of each
  neighbor and what the next version of `ornis` needs from it.
- **RDM-2.3.** **Read again.** The specification author reads them again before presenting the
  plan of a version, before a version is released, and when an automatic watch of a neighbor
  (CIN-3) reports a change.
- **RDM-2.4.** **First line of a plan.** The first line of every version's plan names, for each
  neighbor, the version it needs and whether that version is released today, for example
  "needs Accipiter 0.5.0, not released".
- **RDM-2.5.** **Tell at once.** When a neighbor's release answers a request of `ornis`, or changes
  what a planned version needs, the specification author tells the maintainer at once, with its
  effect on the plan and a recommendation.
- **RDM-2.6.** **Never from memory.** A neighbor's version is always written from its published
  release (a tag with its release notes), never from memory, a branch or an unmerged pull
  request.
- **RDM-2.7.** Before the implementation of a version starts, every needed neighbor version is
  published and passes `ornis-delivery check`
  (FLU-8.4). If one is missing, the version waits. An issue that uses no neighbor
  may start before them when the specification author says so in the issue [Maintainer, decisions 59 and 65].

## RDM-3 Gates of a version

A version is released only when every gate that applies to it passes on the tag commit.

| Gate | What must hold | From |
|---|---|---|
| Checks | Every check of CIN-1 green | 0.1.0 |
| Rule coverage | Every rule in the version's scope (`spec/coverage/<version>.md`) has a passing test that names it | 0.1.0 |
| Delivery | `ornis-delivery check` passes on the files of `ornis` itself and on every neighbor release of the row | 0.1.0 |
| Neighbors | Every neighbor version the row names is a published release (RDM-2.7) | 0.1.0 |
| Three doors | The trial door once INS-2.2 is met, the installer of each system and the containers each install, start, back up, restore and uninstall on every platform that INS-1.7 gives them | 0.3.0; containers 0.4.0 |
| Conformance C2 | The cross-module suite passes on the row of the compatibility table | 0.4.0 |
| Upgrade | Upgrade from the previous version and rollback both pass, with no loss | 0.4.0 |
| Sizing | The measured sizing table is produced; the stated minimum machines pass | 0.3.0 |
| Ease | Non-technical people, without help, complete each task of the console in the stated time; the maintainer finds the people and records the evidence (TST-4) | 0.3.0 |
| Accessibility | WCAG 2.2 AA: automated on every screen, and the manual checklist of TST-4.3 on every release | 0.3.0 |
| Security review | A review independent of the sessions that wrote the code, at the candidate commit | 1.0.0 |
| Engineering review | The same, for architecture and engineering practices | 1.0.0 |

- **RDM-3.1.** A gate is never waived. A version that misses one waits or ships without the
  item that fails it (RDM-4.3).
- **RDM-3.2.** Every version declares its rule scope in `spec/coverage/<version>.md`. A rule
  enters the scope when its function is implemented; it never leaves it.

- **RDM-3.3.** **Test the uncertain first.** Every assumption a later version rests on has a
  plan B written before it is tested:

| Assumption | Plan B |
|---|---|
| Phones resolve the internal name (NET-2.1) | The router assistant (NET-2.6), or an own domain |
| A person installs the local authority on a phone with the guide | Recommend an own domain as the main path |
| A Sigstore bundle verifies offline with the library | Ship the official Sigstore verifier program |
| Pocket ID passes IDP-5 | Rauthy |

- **RDM-3.4.** **Report.** Versions 0.1.0 and 0.2.0 start together and end with a one-page
  report to the maintainer, each assumption green, yellow or red. Only a red reopens a decision.
  The issues of 0.3.0 are prepared before that report, once their rules are merged; those that rest
  on a result of the devices say which one, and no implementation of 0.3.0 starts before the report
  [Maintainer, decision 57].
- **RDM-3.5.** **Pilot.** After 0.3.0, one real installation with real people, at a place the
  maintainer chooses. It measures the installation time, the tasks done without help, the
  failures, and one real restore of a backup. Version 0.5.0 does not start before the pilot
  report and its lessons.

## RDM-4 Release policy

- **RDM-4.1.** Versions follow semantic versioning. Before 1.0.0 a minor version may remove
  or replace a form of `ornis` at once (RDM-4.14). A contract has its own version and never changes this way (RDM-4.16).
- **RDM-4.2.** Each minor version has one theme, planned in RDM-1 before work starts.
- **RDM-4.3.** An item ships only when it is merged, tested and documented. An unfinished item
  moves to the next version; it is never shipped half-done.
- **RDM-4.4.** Between releases, finished work stays on `main`, unreleased.
- **RDM-4.5.** A version lasts at most five days in total, every day counted, weekends included:
  four days of implementation, then one day of freeze, its target date. In the freeze only fixes
  are merged; the version may be released earlier when every gate passes. What is not complete
  at the end of the implementation moves to the next version [Maintainer, decision 48].
- **RDM-4.6.** A patch version only fixes: a defect, a security issue, or a new row of the
  compatibility table that carries a security fix of a neighbor or of the bundled identity
  provider within the committed time (7 days severe, 30 days other). It never adds a feature.
- **RDM-4.7.** No maintenance branches: only the latest version is supported.
- **RDM-4.8.** From 1.0.0, only a major version of `ornis` removes or breaks anything, announced at least one minor version ahead
  (RDM-4.15).
- **RDM-4.9.** Every release publishes notes written for its users: added, changed, fixed,
  replaced, with what changed and how it is written now; the row of the compatibility table; whether the upgrade pauses the service and
  for how long. The notes of the repository are in English (FLU-10.1); the summary the console
  shows before an upgrade is the `summary` of the row, in Spanish and English (CMP-7.3).
- **RDM-4.10.** Before tagging, the RDM-1 row of the version and its rule scope list exactly
  what ships; anything moved out is listed in a later row, never dropped.
- **RDM-4.11.** **Target date.** Every version of RDM-1 has a target date in advance: five days
  after the version before it (RDM-4.5), and at least one day after the promised date of every
  neighbor version it needs (DEP-1). When a neighbor moves its date, the dates of the versions
  that need it move by the same days, at the next sweep, and the maintainer is told
  [Maintainer, decision 49]. On that date the version ships with what is complete; any
  unfinished item moves to the next version (RDM-4.3). The date moves later only for a defect
  that would make the release unsafe, or a neighbor that moved. A version whose items are all
  complete and whose gates all pass may ship earlier.
- **RDM-4.12.** **Days move up.** When the implementation of a version ends before its fourth
  day, the day of freeze starts the next day and the version ships at its end. The next version
  starts the day after, and the target dates of the later versions move earlier by the days
  saved, never before the day after a neighbor version they need (RDM-4.11). The maintainer is
  told the new dates [Maintainer, decision 51].
- **RDM-4.13.** **The date of 0.3.0.** By exception to RDM-4.5 and RDM-4.11, 0.3.0 has no target
  date until its first two issues are merged. The specification author then proposes one from their
  measured times and the dates of the neighbors, and with it the new dates of the pilot and of every
  later version, whose dates in RDM-1 are provisional until then [Maintainer, decision 59].
- **RDM-4.14.** **Before 1.0.0, one form.** What a version replaces is removed in that same version, with all the code that exists only for it:
  its reader, its warnings and any converter. No command converts it. Using the former form is an ordinary error that names the file, the line
  and what to write (CFG-1.5), without knowing the former form: the person corrects the file by hand [Maintainer, decision 89].
- **RDM-4.15.** **From 1.0.0, compatibility.** What is replaced keeps working, with a warning that names the new form, until the next major
  version: what 1.4 replaces works in every 1.x and is removed in 2.0.0. Only a major version removes anything; it is announced at least one minor
  version before. The major version removes all the code of the former form and the tests of compatibility of the versions before, which
  start again from it, and one form is left: using the former one is the error of RDM-4.14 [Maintainer, decision 89].
- **RDM-4.16.** **Always, contracts.** What another project reads (a contract, a schema, an interface) has its own version. It does not break
  without a new version of it, sent before to the projects that use it (DLV-1.4 for C6, CMP-7.4 for the table). Before 1.0.0 `ornis` reads one
  version of each contract, the one in force, and no other (DLV-1.11); from 1.0.0, a major version starts again with only the new one, and the projects that use the contract are told at least one version before [Maintainer, decision 89].
- **RDM-4.17.** **Always, data.** No version loses data of the user: an upgrade takes them to the new version (DLV-11 for a module, UPG-1.23 for
  `ornis`). This is for data, never for what a person writes by hand, such as `ornis.toml` [Maintainer, decision 89].
