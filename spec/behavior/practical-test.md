# The practical test of version 0.2.0

## Purpose

Version 0.2.0 tests what later versions rest on before they are built (RDM-3.3): the two
candidates of the bundled provider against IDP-5, the local authority of NET-2.3, the internal
names of NET-2.1, and the trust installation of NET-2.5, on real devices. It ships one program,
`ornis-practical-test`, and ends with the report of RDM-3.4. Its authority and names code is
the code of NET-2 that version 0.3.0 installs; the program itself is removed in 0.3.0.

## Depends on

`behavior/identity-provider.md` (IDP-4, IDP-5), `behavior/addresses.md` (NET-2, NET-4.1),
`delivery/check.md` (DLV-14.16), `engineering/technology.md` (TEC-1, TEC-2, TEC-3),
`engineering/testing.md`.

## PRT-1 Devices and results

- **PRT-1.1.** **The devices** [Maintainer]: a Windows 11 laptop as the server, a Windows 11
  tablet as the office computer, an Android phone and an Android tablet. Linux is tested in CI
  only. macOS and iOS stay yellow until the pilot (RDM-3.5), and are never reported green.
- **PRT-1.2.** Every item of IDP-5.1 and IDP-5.2, and every point of PRT-4, ends green, yellow
  or red for each candidate. Green: it passed on every device it applies to. Yellow: it passed
  with a limit written next to it, or it could not be tried. Red: it failed.
- **PRT-1.3.** An item that can be checked without a person is checked in CI on Linux and
  Windows (PRT-5); the devices are used only for what needs a person, a phone or a browser of a
  device.

## PRT-2 The program

- **PRT-2.1.** `ornis-practical-test` is a program of the workspace, released with `ornis` 0.2.0
  (the version of the workspace from #82) as a program of the role `helper` of the sheet of
  DLV-14.16, for the five platforms of DLV-2.2. It is a test tool: no module and no later version of
  `ornis` uses it. DLV-7.8 does not apply to it: `start` and `stop` need administrator rights
  (PRT-2.6).
- **PRT-2.2.** Synopsis, in this order:
  `ornis-practical-test start <installation> <candidate>`, where `<installation>` follows
  NET-2.1 and `<candidate>` is `pocket-id` or `rauthy`; `ornis-practical-test stop`;
  `ornis-practical-test --version`. On Windows, a fourth form,
  `ornis-practical-test host <candidate>`, is the service program of PRT-2.7 and is not for a
  person. `--version` prints `ornis-practical-test <version>` and a line end on standard output
  and exits 0, as DLV-14.16 gives for `ornis-delivery`. Exit 0 on success, 1 on a failed step, 2
  on a wrong use. Every wrong use (an unknown
  form, a missing or extra argument, an `<installation>` that fails NET-2.1, an unknown
  `<candidate>`) prints `practical-test.usage` and nothing else.
- **PRT-2.3.** `start` runs, in order, and stops at the first step that fails, printing the text
  of each step as it starts; a failed step prints `practical-test.failed` with the text of that
  step, and nothing after it is started:
  1. The candidate (PRT-3.1), `practical-test.step.candidate`.
  2. The authority and the leaves of `<installation>.local` and `<installation>-id.local`
     (PRT-4.1), `practical-test.step.authority`.
  3. The names (PRT-4.2, PRT-4.4), `practical-test.step.names`.
  4. The candidate as an unprivileged service (PRT-2.7, M7), `practical-test.step.service`; the
     candidate is ready when `https://<installation>-id.local:8443/.well-known/openid-configuration`
     answers `200`, asked once a second, and the step fails when it has not answered after 60
     seconds; then the first administrator (PRT-3.3) and the clients (PRT-3.4).
  5. The test client and the root pages, `practical-test.step.client`.
  6. `practical-test.ready`, and the notice of PRT-2.12 when it applies; then the program waits in
     the foreground until an interrupt.
- **PRT-2.4.** `<data>` is `%ProgramData%\ornis-practical-test` on Windows and
  `/var/lib/ornis-practical-test` elsewhere. `<files>`, the candidate's downloaded program, its
  leaf, the leaf's key and the two secrets of PRT-3.2, is `<data>\<candidate>` on Windows and
  `<data>/<candidate>/files` on Linux. On Windows the leaf, its key and the two secrets are in
  `<data>\<candidate>\credentials\` and the candidate's program in `<data>\<candidate>\`. An
  interrupt of `start`, or `stop`, ends the candidate's service, the test client and the names,
  prints `practical-test.stopped` and exits 0; `stop` does the same when nothing runs. `<data>` is
  kept, so that M5 and M6 can be tried.
- **PRT-2.5.** It opens no outbound connection but the download of PRT-3.1, and the candidate
  opens none (PRT-3.2). It prints no key, no token, no secret and no claim value but those
  PRT-3.4 shows; the one-time link of PRT-3.3 is printed once and written nowhere.
- **PRT-2.6.** `start` and `stop` check first that they run with administrator rights (root, or
  an elevated administrator on Windows); otherwise they print `practical-test.administrator` and
  exit 1, before any step. On macOS, `start` prints `practical-test.unsupported` and exits 1:
  macOS is not tried (PRT-1.1).
- **PRT-2.7.** **The service.** On Linux, the candidate runs as a transient systemd unit
  `ornis-practical-test-<candidate>` with `DynamicUser=yes`,
  `StateDirectory=ornis-practical-test-<candidate>` (that is
  `/var/lib/ornis-practical-test-<candidate>`, outside `<data>`),
  `AmbientCapabilities=CAP_NET_BIND_SERVICE` and the settings of PRC; its program reaches it
  through `BindReadOnlyPaths=<files>/<program>:/run/ornis-practical-test-<candidate>/<program>`,
  where `<program>` is the file name of its address in PRT-3.1, and the unit runs it from that
  path; its leaf, its key and its secrets of PRT-3.2 reach it through `LoadCredential=`, so that
  only the unit reads them. On Windows, it runs as the service
  `ornis-practical-test-<candidate>` of the Service Control Manager under the virtual account
  `NT SERVICE\ornis-practical-test-<candidate>`; its program is `ornis-practical-test host
  <candidate>`, run from a copy that `start` makes of its own program at
  `<data>\<candidate>\ornis-practical-test.exe`. `start` writes the candidate's settings, every
  placeholder filled, as the `Environment` value of the service in the registry (through the door
  of TEC-3); the host starts the candidate in a job object with its own environment, sets nothing
  else, and ends it on the stop request. `stop` removes the service and the copy.
  The candidate's own commands of PRT-3.2 (M5) run with the candidate's service stopped and with
  its settings. On Linux each runs as the transient unit `ornis-practical-test-<candidate>-command`,
  with the same `DynamicUser`, `StateDirectory`, `LoadCredential=`, bind and settings, through
  `systemd-run --wait --pipe`, so that its output reaches only the program; on Windows the program
  runs it itself, as the elevated administrator, in a job object. `{credentials}` of PRT-3.2 is
  the folder of `LoadCredential=` on Linux and `<data>\<candidate>\credentials` on Windows;
  `{state}` is the `StateDirectory` on Linux and `<data>\<candidate>\state` on Windows.
- **PRT-2.8.** **Permissions.** On Linux, `<data>`, `<data>/authority/` and `<files>` belong to
  root with mode `0700`, every key and secret `0600`, the candidate's program `0755`; the
  candidate's state is its `StateDirectory`, which only systemd creates. On Windows,
  `<data>` has explicit, non-inherited entries for SYSTEM and Administrators only; the
  candidate's account gets read and write on `<data>\<candidate>` and read on its leaf and key
  there and on the files of `<data>\<candidate>\credentials` (PRT-3.2), nothing else (PRC-5.4, through the doors of TEC-3).
- **PRT-2.9.** **Language.** Spanish when the language of the system is Spanish (`es`), English
  otherwise. On Linux, the first set of `LC_ALL`, `LC_MESSAGES` and `LANG`; on Windows, the user
  interface language of the system, through the door of TEC-3.
- **PRT-2.10.** **The firewall of Windows.** `start` adds inbound rules of Windows Defender
  Firewall, for the private profile only, through `netsh advfirewall firewall`: one named
  `ornis-practical-test-<candidate>`, TCP 8443, for the candidate's program in `<files>`, and two
  for the program `start` runs from: `ornis-practical-test`, TCP 80 and 443, and
  `ornis-practical-test-names`, UDP 5353, so that the questions of the devices reach the own
  responder (NET-2.1). Each exists before its program listens on its ports, so that Windows asks
  the person nothing; `stop` removes the three. Linux is unchanged.
- **PRT-2.11.** **The ports are checked first.** After PRT-2.6 and before any step, `start`
  checks that TCP 80, 443 and 8443 can be listened on, in that order, and frees them again. The
  first one that cannot prints `practical-test.port-taken` with its number and exits 1: nothing
  was downloaded, created or started.
- **PRT-2.12.** **The network of Windows.** On Windows, when the network of the interface that
  has the address `start` uses is not of the private category, `practical-test.network` is
  printed after `practical-test.ready`: the rules of PRT-2.10 are for the private profile, so no
  other device reaches the test. The program reads the category and never changes it; when it
  cannot be read, nothing is printed.

## PRT-3 The candidates

- **PRT-3.1.** Each candidate is pinned in `spec/platform/practical-test.json`: its version,
  and for each platform the address of the file in its own release and that file's SHA-256, as
  the candidate publishes them. The program downloads the file of its platform into
  `<files>` and runs it only when the SHA-256 matches; a mismatch is a failed step
  (`practical-test.mismatch`). A platform with no file of the candidate prints
  `practical-test.no-file`, fails the step, and is red for M7 on that platform. A candidate whose
  release has no program for any platform, as Rauthy 0.38.4 (source archives only), is red for
  M7 and M18 on every platform and yellow, "could not be tried", for every other item; it is
  still listed, so that the result is recorded, and IDP-5.3 applies.
- **PRT-3.2.** The candidate is never rebuilt or patched (IDP-4.3). Its settings are those of
  `environment` in `spec/platform/practical-test.json`, with `{installation}`, `{state}` (its
  state folder) and `{credentials}` (the folder of its credentials) replaced; nothing else is
  set. The candidate's own commands of M5 are pinned there too, and, under `administration`, the
  header that carries the static administration key and every call of PRT-3.3, PRT-3.4 and
  PRT-5.1 to the administration interface: method, path and body, with `{…}` placeholders
  filled from the answers of the calls before. For Pocket ID the settings serve TLS itself on
  port 8443 (NET-4.2, the bundled provider's row, after the test client's 443) with its leaf,
  turn off every outbound connection it opens, allow no sign-up and no mail, and read two
  secrets from files the program generates at the first start with its randomness interface
  and keeps in `<files>` with the permissions of PRT-2.8: the encryption key (32 bytes) and the static administration
  key (32 bytes, as 64 hexadecimal characters), which the program alone uses, over the
  candidate's administration interface on `https://<installation>-id.local:8443`, which is also
  its issuer (M2).
- **PRT-3.3.** **The first administrator.** The program creates the user `admin`, with no
  e-mail, through the administration interface, then asks the same interface for a one-time
  access link for it (`one_time_link` of `administration`; for Pocket ID the link is
  `https://<installation>-id.local:8443/lc/<token>`, valid for one hour) and prints the link with
  `practical-test.first-administrator`. It never opens the candidate's own
  first-start page, which anyone on the network could claim. Every `start` prints a new link: one
  that finds the user `admin` creates nothing and asks only for the link, so that a link that
  expired, or was lost with a step that failed later, stops nobody.
- **PRT-3.4.** **The clients.** The program registers one client, `ornis-practical-test`: public,
  with PKCE `S256` (M17), redirect address `https://<installation>.local/callback`, access
  tokens of 300 seconds (M19) through the candidate's setting for that client (for Pocket ID,
  `accessTokenDurationMinutes` `5` in the call `create_client`). The test client
  at `https://<installation>.local/` starts the sign-in with `max_age=0` (M15) and the scopes
  `openid profile groups offline_access`. The program calls `create_client` of `administration`
  in the run that calls `create_administrator`, and `update_client` in every other run; when
  `update_client` answers `404`, because an earlier run ended before it, `create_client`;
  the program, not the browser, exchanges the code, so
  that no token reaches the browser. The page then shows, under these names and with no other
  text: `sub`, `auth_time`, `groups` (the groups in the order of the token, separated by one
  space, as `scope`), `scope`, `expires_in` (the lifetime of the access token in
  seconds: `exp` minus `iat` of the access token when it is a JWT with both claims, and the
  `expires_in` of the token answer otherwise, which is the time left and may be one second
  less), and `introspection`, `yes` when the candidate's introspection answers `active` for
  that access token, authenticated as the candidate allows a public client, and `no` otherwise
  (M13). The program then drops the tokens; it keeps no data of the person (PRI-6).
- **PRT-3.5.** **Across runs.** A second `start` reuses `<data>`: the same authority, so that a
  device trusts the root once (P2), and the same candidate state, so that M5 and M6 can be
  tried. The root key is never written: it is dropped once the intermediate is signed, since the
  test keeps no backup (NET-2.3). The intermediate and its key are read back from
  `<data>/authority/`, with the `<installation>` it was made for.
- **PRT-3.6.** **A change of address (M6).** A `start` whose `<installation>` differs from the
  one of `<data>/authority/` creates a new authority and new leaves for the new names, in place
  of the old ones and keeps the candidate's state; with the new link of PRT-3.3 a passkey is
  registered again on the new name; the client gets the new
  redirect address (PRT-3.4). Each device then installs the
  new root (P2).

## PRT-4 The authority and the names

- **PRT-4.1.** The authority is that of NET-2.3, for the names of NET-4.1 under the
  installation, with leaves of NET-2.7. Its root certificate is served as a file at
  `http://<installation>.local/root`, the only plain HTTP address, which serves nothing else;
  `http://<installation>.local/` shows the QR code of that address and the fingerprint, as NET-2.4
  states them.
- **PRT-4.2.** The names follow NET-2.1 and NET-2.2: the system responder first, the own
  responder (mdns-sd) where none runs, and always on Windows (TEC-2). The program prints which
  responder it used.
- **PRT-4.3.** Points tested on the devices, each green, yellow or red:

| Point | What | Rule |
|---|---|---|
| P1 | Each device resolves both names | NET-2.1 |
| P2 | The root is installed on each device with the steps of the guide, and the fingerprint compared | NET-2.4 |
| P3 | Each browser of each device opens both names with no warning | NET-2.5 |
| P4 | A leaf for a name outside the installation, and one for an IP address, are rejected by each browser | NET-2.3 |
| P5 | The system responder and the own responder do not disturb each other: on Windows, the names of the test and the computer's own name both answer | TEC-2 |

- **PRT-4.4.** **The names are proved, not supposed.** Once both names are registered, `start`
  asks for each one as another device would, with a multicast DNS question of type A from a
  socket that is not the responder's, on the interface of the address it uses, for at most 10
  seconds each. A name with no answer, or without that address in it, prints
  `practical-test.name-silent` with the name and fails the step. A name that another device
  answers (NET-2.2) prints `practical-test.name-taken` with the name and that device's address,
  and fails the step.

## PRT-5 Checks in CI

- **PRT-5.1.** A CI job runs on Linux and Windows for each candidate: it starts the program,
  drives the candidate's screens and the test client with Playwright and a virtual authenticator
  of Chromium, and writes `practical-test-results.json`: a JSON array, sorted by `candidate`,
  `platform` and `item`, of objects with `candidate`, `platform` (a platform of DLV-2.2),
  `item` (`M1` to `M19` or `P4`), `result` (`green`, `yellow` or `red`) and `note` (English, one
  sentence, empty when green). Each item is checked so:

| Item | The job does | Green when |
|---|---|---|
| M1 | Registers a passkey for `admin` through the link of PRT-3.3, then signs in on the test client | The page shows `sub` |
| M2 | Reads the discovery document and the published keys | Issuer is `https://<installation>-id.local:8443`, and at least one key |
| M3 | Uses the link of PRT-3.3 once, then again | First use signs in; second is refused |
| M4 | Puts `admin` in the group `ornis-test` and signs in again | `groups` holds `ornis-test`; yellow when `scope` does not follow the groups |
| M5 | Stops the candidate, saves its state with its own export command (PRT-2.7), restores it into an empty state, starts again and signs in | The same `sub` |
| M7 | Reads the account of the candidate's process, then stops the service | Not an administrator; it stops within 10 seconds |
| M8 | Deactivates a second invited person through the administration interface, then uses that person's refresh token | Refused |
| M9 | Reads the largest memory of the candidate's process during the job | Always green; `note` states the MiB |
| M10 | Uses the refresh token of `offline_access` | A new access token |
| M11 | Creates a second person and a one-time link for them, with no mail server | The link signs them in |
| M12 | Creates, on the candidate's screens, an administration key limited to people and groups, then invites, changes a group, deactivates and reads changes with it, and tries to create a client | The four pass and the client is refused; red when the candidate has only all-or-nothing keys |
| M13 | Reads `introspection` on the test client | `yes`; yellow `no`, stating the absence |
| M15 | Signs in twice with `max_age=0` | The authenticator is asked both times, and `auth_time` grows |
| M16 | Sends 400 failed sign-in requests and 400 wrong one-time links in 10 seconds | Some are answered 429 |
| M17 | Asks for a code without PKCE, and asks for `response_type=token` | Both refused |
| M19 | Reads `expires_in` | 300 |
| P4 | Signs, in the test only, a leaf for `other.local` and one for `127.0.0.1` with the intermediate key, serves each, and opens them in Chromium | Both refused by Chromium |

- **PRT-5.2.** The job runs on every pull request that changes the program or the pinned file,
  and on the tag of 0.2.0; its results file is attached to that release.
- **PRT-5.3.** M6, M14, M18, P1, P2, P3, P5, and the improvable items of IDP-5.2, are judged on
  the devices of PRT-1.1 with the maintainer's guide, in Spanish, written by the specification
  author outside the repository, or, for M18, by the specification author from the candidate's
  published pages.

## PRT-6 Texts

The program prints these texts, from the catalog in Spanish and English (ENG-1.9), in the
language of PRT-2.9, each with a line end on standard output, as `--version`. The English text
is given here; the Spanish one is its exact translation with *usted* (EXP-4.3), written in the
catalog and checked in review.

| Key | English |
|---|---|
| `practical-test.usage` | Use: ornis-practical-test start <installation> <candidate>, ornis-practical-test stop, or ornis-practical-test --version. The candidate is pocket-id or rauthy. |
| `practical-test.administrator` | Run this program as an administrator. |
| `practical-test.unsupported` | This test does not run on macOS. |
| `practical-test.step.candidate` | Getting the provider {candidate} {version}. |
| `practical-test.step.authority` | Creating the local authority. |
| `practical-test.step.names` | Publishing the names with {responder}. |
| `practical-test.step.service` | Starting the provider. |
| `practical-test.step.client` | Starting the test client. |
| `practical-test.port-taken` | Port {port} of this computer is in use. If a test was left running, run ornis-practical-test stop; otherwise close the program that uses it. Then start again. |
| `practical-test.name-silent` | Nothing on the network answers {name}. The devices would not find this computer. |
| `practical-test.name-taken` | Another device, {address}, already uses {name}. Start again with another installation name. |
| `practical-test.ready` | Ready. On each device, first open {root}, then {client}. |
| `practical-test.network` | The network of this computer is not private, so no other device reaches this test. Mark it as private in the network settings of Windows. |
| `practical-test.first-administrator` | Open this link once, within one hour, to register a passkey for the administrator: {link} |
| `practical-test.failed` | The step "{step}" failed. Nothing else was started. |
| `practical-test.mismatch` | The file of {candidate} is not the one published. It was not run. |
| `practical-test.no-file` | {candidate} publishes no program for this system. |
| `practical-test.stopped` | Stopped. The data stays in {data}. |
