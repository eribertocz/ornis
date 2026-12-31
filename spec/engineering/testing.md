# Testing

## Purpose

How every rule is proved: unit and conformance tests, fuzzing, the joint test of the platform,
the tests with people, and the machines they run on.

## Depends on

[`../README.md`](../README.md) (CNV-2.2), [`../platform/compatibility-table.md`](../platform/compatibility-table.md)
(CMP-4), [`../behavior/experience.md`](../behavior/experience.md) (EXP), [`performance.md`](performance.md) (PRF).

## TST-1 Rules and tests

- **TST-1.1.** Tests of a rule are written first, seen to fail, then the rule is implemented.
- **TST-1.2.** Every rule has one verification kind, written in `spec/coverage/<version>.md`:
  `test`, `ci-check`, `review`, `people`, `measurement` or `release`. A rule of kind `test` has a
  test whose name contains its identifier (`acs_3_1_…`); every row of a "Test cases" table is a
  test. The check `rule-coverage` covers kinds `test` and `ci-check`; the others are a checklist of
  the release pull request, each with its evidence.
- **TST-1.3.** A flaky test is a defect: it is fixed, never retried or skipped.
- **TST-1.4.** Test data is invented. Module behavior comes only from published releases and
  examples, never from a module's private code.
- **TST-1.5.** A defect fix includes a test that fails without the fix.

## TST-2 Levels

| Level | What | Where |
|---|---|---|
| Unit | Pure logic, with test clocks and randomness | Every pull request |
| Conformance | One test per rule, against fixtures | Every pull request |
| Fuzz | Each parser of untrusted input: tar, gzip, zip, OCI, JSON, Sigstore bundles, discovery documents | Every pull request, 60 seconds per target; corpora committed |
| Console | Playwright, axe-core, image tests in the official Playwright container, for Chromium, Firefox and WebKit, references per engine | Every pull request touching the console |
| Platform | The joint test C2 on a row (CMP-4) | Every row |
| People | EXP-1.5, IDP-5.2, RDM-3.5 | Before each release; the pilot |

## TST-3 Platform test

- **TST-3.1.** The joint test, whose cases between modules are those of XMC, runs on every platform and door of INS-1.7: installation, sign-in by
  each identity path, role mapping, one end-to-end query with its signed receipt verified, backup
  and restore, upgrade from the previous row and its return, uninstall.
- **TST-3.2.** It uses only published releases and examples of the modules (CMP-4.3).
- **TST-3.3.** Passkeys are automated with the virtual authenticator of Chromium; Safari and Firefox
  passkeys are checked in the people tests.

## TST-4 Tests with people

- **TST-4.1.** At least 3 persons [Default] who are not technical and have never used Ornis, per
  release from 0.3.0. The maintainer finds them. Each task is timed (PRF); a task done without
  help within its limit passes.
- **TST-4.2.** Image tests compare with the approved reference of each engine within 0.1 % of
  pixels [Default]; how the console looks on each real system is checked by review.
  - *Which images there are.* Each page that the maintainer approved as a page has its four (light and dark, phone and desktop) in every engine. A state that has a sketch of its own has the four in Chromium
    and two in Firefox and WebKit: light on a phone, dark on a desktop. A state without a sketch has none: its test looks at what it says and does.
  - *Which one has what* is a list beside the images. The test fails for an image without its line, for a line without its image, and for a sketch of a state that is in neither.
- **TST-4.3.** Manual accessibility checklist, every release: keyboard only, NVDA on Windows,
  VoiceOver on macOS and iOS, TalkBack on Android, 200 % zoom.

## TST-5 Machines

- **TST-5.1.** The joint test runs in fresh virtual machines built from pinned images on the free
  GitHub-hosted runners of this public repository (Linux runners with KVM for Linux and Windows
  evaluation images; macOS runners as they are). No machine is paid for [Maintainer, decision 30].
- **TST-5.2.** Each reference machine has the memory of INS-7.1 and nothing installed but the
  reference system of DLV-2.3.
