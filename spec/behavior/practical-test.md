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

- **PRT-2.1.** `ornis-practical-test` is a program of the workspace, released with `ornis`
  0.2.0 as a program of the role `helper` of the sheet of DLV-14.16, for the five platforms of
  DLV-2.2. It is a test tool: no module and no later version of `ornis` uses it.
- **PRT-2.2.** Synopsis, in this order:
  `ornis-practical-test start <installation> <candidate>`, where `<installation>` follows
  NET-2.1 and `<candidate>` is `pocket-id` or `rauthy`; `ornis-practical-test stop`;
  `ornis-practical-test --version`. Exit 0 on success, 1 on a failed step, 2 on a wrong use.
- **PRT-2.3.** `start` runs, in order, and stops at the first step that fails, printing its
  text of PRT-6; a failed step prints `practical-test.failed` with the text of that step:
  1. The candidate (PRT-3).
  2. The authority (PRT-4.1) and the leaves of `<installation>.local` and
     `<installation>-id.local`, under `<data>/authority/`.
  3. The names (PRT-4.2).
  4. The candidate as an unprivileged service (IDP-4.3, M7), on port 443 of
     `<installation>-id.local`, with its leaf.
  5. The test client (PRT-3.4) on port 443 of `<installation>.local`.
  6. The address of the test client and of the root page of NET-2.4, printed, then the
     program waits in the foreground until `stop` or an interrupt.
- **PRT-2.4.** `<data>` is `%ProgramData%\ornis-practical-test` on Windows and
  `/var/lib/ornis-practical-test` elsewhere, created with the permissions of PRC. `stop` ends the
  services and unregisters the names; it keeps `<data>`, so that M5 and M6 can be tried.
- **PRT-2.5.** It opens no outbound connection but the download of PRT-3.1. It prints no key, no
  token, no one-time link secret and no claim value but those PRT-3.4 shows.

## PRT-3 The candidates

- **PRT-3.1.** Each candidate is pinned in `spec/platform/practical-test.json`: its version,
  and for each platform the address of the file in its own release and that file's SHA-256, as
  the candidate publishes them. The program downloads the file of its platform and runs it only
  when the SHA-256 matches; a mismatch is a failed step. A platform with no file of the
  candidate is red for M7 on that platform, and the step fails. A candidate whose release has no
  program for any platform, as Rauthy 0.38.4 (source archives only), is red for M7 and M18 on
  every platform; it is still listed, so that the result is recorded, and IDP-5.3 applies.
- **PRT-3.2.** The candidate is never rebuilt or patched (IDP-4.3); its configuration is the one
  its documentation gives for passkeys only (IDP-4.5), access tokens of 300 seconds (M19), and
  the clients of PRT-3.4.
- **PRT-3.3.** The first administrator is created by the one-time link of M3, printed once on
  the console of the program and never written to a file or a log.
- **PRT-3.4.** **The test client** is a public client with PKCE (M17). Its page signs in with
  `max_age=0` (M15), then shows, for the signed-in person: `sub`, `auth_time`, the groups, the
  `scope` of the access token and its lifetime in seconds, and whether introspection answers
  (M13). It never shows or stores a token. It holds no data of the person after the page closes
  (PRI-6).

## PRT-4 The authority and the names

- **PRT-4.1.** The authority is that of NET-2.3, for the names of NET-4.1 under the
  installation, with leaves of NET-2.7. Its root certificate is served as a file and as the QR
  code with its SHA-256 fingerprint of NET-2.4, on `http://<installation>.local/root`, the only
  plain HTTP address, which serves nothing else.
- **PRT-4.2.** The names follow NET-2.1 and NET-2.2: the system responder first, the own
  responder (mdns-sd) only where none runs (TEC-2). The program prints which responder it used.
- **PRT-4.3.** Points tested on the devices, each green, yellow or red:

| Point | What | Rule |
|---|---|---|
| P1 | Each device resolves both names | NET-2.1 |
| P2 | The root is installed on each device with the steps of the guide, and the fingerprint compared | NET-2.4 |
| P3 | Each browser of each device opens both names with no warning | NET-2.5 |
| P4 | A leaf for a name outside the installation, and one for an IP address, are rejected by each browser | NET-2.3 |
| P5 | The system responder and the own responder do not disturb each other | TEC-2 |

## PRT-5 Checks in CI

- **PRT-5.1.** A CI job runs on Linux and Windows for each candidate: it starts the program,
  drives the provider's screens and the test client with Playwright and a virtual authenticator
  of Chromium, and records M1 to M5, M7 to M13, M15 to M17 and M19, and P4 for Chromium. Each
  result is written to `practical-test-results.json`, one object per candidate, platform and
  item, with `result` green, yellow or red and a `note`.
- **PRT-5.2.** The job runs on every pull request that changes the program or the pinned file,
  and on the tag of 0.2.0; its results file is attached to that release.
- **PRT-5.3.** M6, M14, P1, P2, P3, P5, and the improvable items of IDP-5.2, are tried on the
  devices of PRT-1.1 with the maintainer's guide, in Spanish, written by the specification
  author outside the repository.

## PRT-6 Texts

The program prints these texts, from the catalog in Spanish and English (ENG-1.9), choosing the
language of the system and English otherwise.

| Key | English | Spanish |
|---|---|---|
| `practical-test.step.candidate` | Getting the provider {candidate} {version}. | Descargando el proveedor {candidate} {version}. |
| `practical-test.step.authority` | Creating the local authority. | Creando la autoridad local. |
| `practical-test.step.names` | Publishing the names with {responder}. | Publicando los nombres con {responder}. |
| `practical-test.step.service` | Starting the provider. | Iniciando el proveedor. |
| `practical-test.ready` | Ready. On each device, first open {root}, then {client}. | Listo. En cada dispositivo, abre primero {root} y después {client}. |
| `practical-test.first-administrator` | Open this link once to create the first administrator: {link} | Abre este enlace una sola vez para crear el primer administrador: {link} |
| `practical-test.failed` | The step "{step}" failed. Nothing else was started. | Falló el paso "{step}". No se inició nada más. |
| `practical-test.mismatch` | The file of {candidate} is not the one published. It was not run. | El archivo de {candidate} no es el publicado. No se ejecutó. |
| `practical-test.no-file` | {candidate} publishes no program for this system. | {candidate} no publica un programa para este sistema. |
| `practical-test.stopped` | Stopped. The data stays in {data}. | Detenido. Los datos quedan en {data}. |

The page of the test client starts the sign-in when it opens, and then shows each field of
PRT-3.4 under its claim name, as written there, without other text.
