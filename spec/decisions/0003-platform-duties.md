# 0003 Platform duties of `ornis`

- **Date:** 2026-12-19
- **Decided by:** the maintainer (product, scope, risk, cost) and the specification author
  (technical), as marked.

Each line is one decision of the design conversation of 2026-12-19, in English. The rules that
carry it are named; the rules win over this summary.

| # | Decision | By | Rules |
|---|---|---|---|
| 1 | Security fixes within 7 days (severe) and 30 days (other) | Maintainer | UPG-4.1 |
| 2 | Four factory roles: Reader, Author, Administrator, Auditor | Maintainer | ACS-1 |
| 3 | Administrator rights of the computer at install (see 36); user-account fallback | Maintainer | INS-3.2, INS-3.5 |
| 4 | Daily backups, 7 daily and 4 weekly kept, on another disk | Maintainer | BKP-1 |
| 5 | Backups always encrypted; recovery key shown once; its loss accepted as a risk | Maintainer | BKP-2 |
| 6 | A one-person company also signs in with a passkey | Maintainer | PRI-7, IDP-1 |
| 7 | Changing provider without coexistence, by confirmed pairs, undoable | Maintainer | IDP-6 |
| 8 | Outside copy of the seals offered and recommended | Maintainer | BKP-4 |
| 9 | Growing to several computers by an assistant | Maintainer | GRW |
| 10 | Experience standard | Maintainer | EXP |
| 11 | Moving is restoring; keep the address | Maintainer | BKP-5 |
| 12 | Upgrades go row by row, never one piece | Maintainer | UPG-1 |
| 13 | First start in 15 minutes; text of the identity question | Maintainer | INS-6 |
| 14 | Product texts professional and exact | Maintainer | EXP-4.2 |
| 15 | Spanish and English | Maintainer | EXP-4.3 |
| 16 | Practical test of the bundled provider | Maintainer | IDP-5 |
| 17 | Joint test C2 gates every row | Specification author | TST-3, CMP-4 |
| 18 | Sign-in screens belong to the provider (screen of roles: see 35) | Maintainer | IDP-3 |
| 19 | Modern and old company providers; three choices | Maintainer | IDP-2 |
| 20 | Administration inside Ceyx; own screens only for first start, pauses and rescue | Maintainer | ADM |
| 21 | No borrowed name: `ornis` operates no address or certificate service | Maintainer | NET-3.1 |
| 22, 23 | Address fixed on the first day; local authority or ACME; no service of the maintainer | Maintainer | NET |
| 24 | Lasting notices, a general Ceyx mechanism | Maintainer | NTC, OPEN-4 |
| 25 | Coherent backup instant; weekly restore test | Specification author | BKP-1.4, BKP-3 |
| 26 | One alias list for a change of provider | Specification author | IDP-6.3, OPEN-3 |
| 27 | Computer targets 8 GB and 4 GB, to be measured | Maintainer | INS-7 |
| 28 | Technology | Maintainer | ENG-1, `engineering/technology.md` |
| 29 | Apache-2.0 for `ornis` and Nucifraga; dependency license list | Maintainer | ENG-1.5, OPEN-8 |
| 30 | No signature is ever paid for | Maintainer | CIN-2.6, INS-3.5 |
| 31 | Three doors, one program; C6 requirement 13 | Maintainer | INS-1, DLV-2.5 |
| 32 | Ceyx interface tokens; sketches approved before building | Maintainer | EXP-7 |
| 33 | Processes; pause icon | Maintainer | PRC |
| 34 | Test the uncertain first; macOS last; a pilot; second passkey and local rescue | Maintainer | RDM-3.3 to RDM-3.5, INS-1.7, ADM-5 |
| 35 | Administrators and roles; the screen of roles belongs to `ornis` | Maintainer | ACS |
| T1 | Ports and names per service; `ornis` takes 443 only while Ceyx is stopped | Specification author | NET-4 |
| T2 | Rescue link 15 minutes, first-administrator link 60 minutes | Specification author | ADM-5.3, INS-6.6 |
| T3 | Review of 2026-12-19 by three reviewers without context: Accipiter permissions are scopes, not model roles; one-time links of 128 bits in the fragment; first start gated by its link; backups to two recipients and signed; two-level authority; two-label `.local` names; console on its own name; updater and issuing helper; Windows service host; C6 bindings, probe and backup verification | Specification author | ACS-1.4, IDP-8, INS-6.2, BKP-2, NET-2.3, NET-4.1, PRC-5, PRC-2.1, DLV-6.6, DLV-8.4, DLV-10.6 |
| 36 | The administrator rights of the computer are asked once, at installation; a limited updater applies later rows | Maintainer | PRC-5.2, UPG-1.3 |
| 37 | Reference systems still fixed by their maker; older systems install with a warning; macOS on Intel announced optional | Maintainer | DLV-2.2, INS-5.4 |
| 38 | Podman first in the guide; Docker Engine supported; Docker Desktop with a warning | Maintainer | INS-4.2 |
| 39 | Invitations never carry Administrator; only the first-start link creates one; honest bound of the cut per provider | Maintainer | ACS-2.2, ACS-4.1, ACS-4.2, INS-6.5 |
| 40 | Free open-source Windows signature asked for at the start of 0.1.0; modules asked to sign the same way, mandatory in C6 2.0; Smart App Control detected | Maintainer | INS-3.6, OPEN-12, CIN-2.6 |
| 41 | The specification author opens each request as an issue in the module's repository; only issues and comments there | Maintainer | FLU-8.1 |
| 42 | Plan of 0.1.0: fourteen issues, implemented in parallel; target date 2026-12-26, freeze 2026-12-24 | Maintainer | RDM-1, RDM-4.11 |
| 43 | The library `object` approved, to read Linux programs for the glibc check; a sweep of the requests and pull requests every 4 hours | Maintainer | TEC-1, DLV-2.3, FLU-12.2 |
| 44 | The table of dependencies of the platform, kept by `ornis`: one file, a pinned board with lights, a warning on the module's request issue; every module, Nucifraga included, reads the board and keeps its own needs | Maintainer | DEP, CIN-3.3 |
| 55 | Menura's release workflow `.github/workflows/release-distribution.yml` recorded in CMP-6, released at once as `ornis` 0.1.1 | Maintainer | CMP-6, RDM-1 |
| 56 | The practical test on the devices stopped at P1 on Windows: the fault is fixed and proved in CI first, released as `ornis` 0.2.1, and only then the maintainer repeats the test | Maintainer | RDM-1, PRT-4.3 |
| 57 | The next version is specified and its issues prepared ahead, medium or large and explicit; its implementation waits for the report and the neighbors | Maintainer | RDM-3.4, RDM-2.7, FLU-4.3 |
| 58 | After the practical test, the own domain is offered and never required for several devices; the local authority stays a normal path, set up by whoever installs | Maintainer | NET-1.2, NET-1.3, RDM-3.3 |
| 59 | 0.3.0 loses its target date of 2026-12-30; a new one is set from the measured times of its first two issues; #154 starts now, before the neighbors publish | Maintainer | RDM-1, RDM-2.7, RDM-4.13 |
| 60 | The library `jiff` approved, for the time zones; UTC when the zone of the computer cannot be read (0004) | Maintainer | TEC-1, PRC-4.3 |
| 61 | The library `rustix` approved: free space of a disk, and files opened without following links; already in the program through `zbus` | Maintainer | TEC-1, PRC-8, PRC-5.6 |
| 62 | The libraries `lettre`, for mail, and `jsonwebtoken`, for tokens, approved (0005) | Maintainer | TEC-1, ACS-6.2, ADM-1 |
| 63 | The browser library `qr`, that draws and reads the code of the recovery sheet, approved (0006) | Maintainer | TEC-1, BKP-2.3, BKP-5.1 |
| 64 | The server door works with an own domain or a company certificate, and not with an internal `.local` address: many devices never ask a name server for such a name. An office with an internal address changes to an own domain before it moves to a server. Approved by the merge of this change | Maintainer | INS-4.5, BKP-5.8 |
| 65 | The specification author decides which issues that use no neighbor start before the neighbors publish; #210 of 0.3.0 does | Maintainer | RDM-2.7 |
| 66 | The sketches of 0.3.0 approved as the minimum that the real screens must meet, with a plainer identity question that replaces the text of decision 13 | Maintainer | EXP-7.3, EXP-7.5, INS-6.4, ACS-6.2 |
| 67 | A module acts for a person with the refresh tokens of the provider and one client for each level of permission. `ornis` is never an issuer of tokens: it would make each person another one for the modules, and its key could speak for everybody | Specification author | IDP-7.5, `requests/nucifraga.md` |
| 68 | A patch 0.2.2 brings the stricter check of images and archives, and C6 1.1 with it, before 0.3.0: a defect of security does not wait for a version without a date, and the modules need a published check that knows the optional fields. Proposed on 2026-12-23, in force with the maintainer's merge | Specification author | RDM-1, RDM-4.6, DLV-3.11 |
| 69 | C6 1.2 is written before Nucifraga is installed, because most of it serves every module, and `ornis-delivery` knows it in 0.4.0: 0.2.2 is closed with 1.1, no module of 0.3.0 waits for it, and 0.4.0 brings the undo and the server door that it serves. Proposed on 2026-12-23, in force with the maintainer's merge | Specification author | DLV-6.9, DLV-7.9, DLV-7.10, DLV-10.9, DLV-10.10, RDM-1 |
| 70 | The ten requests of issue #258 are accepted for what they give to the platform. Their fields go in C6 1.3, checked from 0.5.0; what the console needs goes in 0.6.0; and the versions 1.1.0 and 1.2.0 take the rest, after 1.0.0 so that its date does not move. Proposed on 2026-12-23, in force with the maintainer's merge | Specification author | RDM-1 |
| 71 | One session for each issue, never used again; sessions work at the same time only when they share no file, in place of decision 45; subagents only read, at most two at a time | Maintainer | FLU-4.5, FLU-12.3, FLU-13.5 |
| 72 | A session may download a dependency of the product that this repository pins, and read its public source, without asking each time | Maintainer | FLU-5.9 |
| 73 | `age` is used although a crate of its build, `basic-toml`, is unmaintained (RUSTSEC-2026-0374): one exception, for that advisory alone, until `age` leaves it (#289) | Maintainer | TEC-1, ENG-1.5 |
| 74 | The 29 screens built in #280 and the 13 new sketches are approved as the base; the product must be premium and fluid, with subtle movement | Maintainer, 2026-12-24 | EXP-7.5, EXP-7.6 |
| 75 | The bundled provider is accepted by the SHA-256 that the signed table of `ornis` states, and what its authors signed is verified when the row is written: they publish one attestation of the release, made on their own runner, and not a bundle beside each file (#322). In force with the maintainer's merge | Specification author | IDP-4.3, CMP-3.2 |
| 76 | The logo of Ornis: one bird, of one shape in three sizes, for "ornis" is "bird" in Greek and each module has the name of one (#327). In force with the maintainer's merge | Maintainer | EXP-7.7, IDP-3.2 |
| 77 | Pebble and BIND 9 are used in the tests of the own domain, so that the exchange is tried against programs that others wrote; neither is shipped. FLU-5.9 holds for the version that `tests/acme/` names (#329). In force with the maintainer's merge | Maintainer | TEC-1, FLU-5.9 |
| 78 | A token carries only the scopes that its client asks for, and the issuer of a company never gives those of administration, because a module holds the tokens of whoever signs in to it. No new piece: it is the claim policy that each client already has. In force with the maintainer's merge | Specification author | ACS-1.11, IDP-7.7 |
| 79 | The last step of uninstalling is on the computer, because one message of a taken over `ornis` would otherwise delete the installation. It costs one step, once. In force with the maintainer's merge | Specification author | ADM-8.1, ADM-8.3, PRC-5.2 |
| 80 | A row holds the digest of the release sheet of each module, and CI and the updater check that its releases fit, each time. In force with the maintainer's merge | Specification author | CMP-1.5, CMP-2.5 |
| 82 | 0.3.0 waits for Ceyx 0.5.0 and for an Accipiter that reads the manifest of its Mergus: an installation without a figure proves nothing, and the pilot would have no dashboard | Maintainer, 2026-12-25 | RDM-1, CMP-1.3 |
| 83 | An installation without data, model or dashboards is complete. Entering a project and the passwords of its sources is of Mergus, and putting a semantic model in use is of Accipiter and Ceyx: `ornis` adds no page and no command for them, by the rule of the vision "if one module uses it, it goes in that module" | Maintainer, 2026-12-25 | PRI-1, PRI-2 |
| 84 | The chain of the published programs is proved every day from 0.3.0, before any installer, because modules that were right alone could not read each other. In force with the maintainer's merge | Maintainer, 2026-12-25 | XMC-3 |
| 85 | The only exception to decision 83: `ornis` begins the import of the work that a person made with Mergus alone, in 0.5.0, because only `ornis` can stop the Mergus that it installed, keep a copy before and put it back. It is offered in an installation that exists and not in the first start. Reading the file, its versions, the secrets of the sources and turning it on are of Mergus | Maintainer, 2026-12-25 | DLV-10.11 |
| 86 | The maintainer gave the official identity of Ornis on 2026-12-26. Its logo takes the place of that of decision 76; the colors of the screens are still those that Ceyx publishes (EXP-7.1). In force with the maintainer's merge | Maintainer | EXP-7.7, IDP-3.2 |
| 87 | What CI downloads is compared with a SHA-256 of this repository, and each value says whether the signature of its origin was verified: in 0.3.0 the pins and the tools of the release workflow, in 0.5.0 those that only test. The packages that `apt` installs and the tools of `cargo install --locked` are checked by their own installer. No date moves | Maintainer, 2026-12-26 | CIN-1.4 |
| 88 | A patch 0.2.3 records the release workflow of Nucifraga, so that its 0.1.0 passes the delivery check, as 0.1.1 did for Menura. In force with the maintainer's merge | Specification author | CMP-6 |
| 89 | A new recovery key is allowed by the key in use, or by an administrator of the computer when it is lost. The updater is left out: the backup helper checks both by itself. In force with the maintainer's merge | Specification author | BKP-2.11 |
