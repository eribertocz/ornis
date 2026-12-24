# Engineering standards

## Purpose

The rules every program of `ornis` follows: language, structure, size, errors, determinism and
dependencies. They are the same as in the module repositories, so that a reviewer of one reads
the others without surprise.

## Depends on

[`../delivery/contract.md`](../delivery/contract.md) (DLV-2).

## ENG-1 Code

- **ENG-1.1.** Programs are written in Rust, stable channel, pinned in `rust-toolchain.toml`.
  Scripts of CI are Python 3 using only the standard library, run with `-I`.
- **ENG-1.2.** No `unsafe`, except in the crates that wrap a system interface with no safe
  wrapper, listed in TEC-3: each sets `#![deny(unsafe_code)]`, allows it in one module, and
  writes a `// SAFETY:` comment on every block. Every other crate sets `#![forbid(unsafe_code)]`.
  No `unwrap`, `expect` or `panic!` outside tests.
- **ENG-1.3.** A function has at most 50 lines and a code file at most 400, tests not counted.
  Only the maintainer approves an exception, in `size-exceptions.toml`; no file exceeds 600
  lines.
- **ENG-1.4.** One responsibility per crate, module, file and function. Dependencies between
  crates point one way, and a test checks the graph.
- **ENG-1.5.** Every dependency (library, framework, tool, action) is approved in `deny.toml` or
  `browser-dependencies.toml` and meets all of these: it implements an open standard where one
  exists; it is current and actively maintained by its official maintainers; it is widely used;
  its license is compatible with the platform; it has no open security advisory. A dependency
  that misses one of them is never added: the specification author brings it to the maintainer,
  with a recommendation, and only the maintainer approves it, by a pull request.
- **ENG-1.6.** Every failure is a typed error or finding with a code of
  `spec/reference/codes.md` (generated from the "Fields and codes" tables). No message shows a secret (PRI-6).
- **ENG-1.7.** Clock and randomness enter only through their interfaces. The same input, clock and
  randomness give byte-identical output on every required platform. The one exception is a key, a signature or an encryption
  made inside a library of TEC-1: it takes its randomness from the system by itself, and no test compares its bytes.
- **ENG-1.8.** Every public item is documented. No global mutable state.
- **ENG-1.9.** A text a person reads is a key of a text catalog, never a literal in code. The
  catalog has Spanish and English, both complete; Spanish addresses the person as *usted*, as in
  Ceyx. A new language is a new catalog file, with no change of code. What only the browser shows is in
  the catalog of the console, `console/catalog/`; a text that a program also says is only in that of the
  programs, `crates/ornis-catalog/catalog/`, and the console reads it from there when it is built.
- **ENG-1.10.** A refactor and a behavior change never share a commit.
- **ENG-1.11.** The installation console is a browser application served by the `ornis` program.
  Its logic is plain TypeScript in strict mode, with no `any` and no non-null assertion; Svelte
  only draws. Its dependencies are approved in `browser-dependencies.toml`.
- **ENG-1.12.** A color, a size, a typeface or a duration of the console is a design token, never
  a literal.
- **ENG-1.13.** The console meets WCAG 2.2 level AA and works from 320 px wide (phone) up.
- **ENG-1.14.** The programs open no outbound connection outside the list of CFG-3, and a test
  captures the network of the joint test to check it.
- **ENG-1.15.** No log, trace, error or address holds a secret, a token, the recovery key of the
  backups or a one-time link.

## ENG-2 Tests

- **ENG-2.1.** The tests of a rule are written first and seen to fail.
- **ENG-2.2.** Every rule has a test whose name contains its identifier (`dlv_4_2_…`).
- **ENG-2.3.** Release files of modules used in tests are fixtures built by the tests and signed
  with a test signing identity, never copies of a real release.
- **ENG-2.4.** A defect fix includes a test that fails without the fix.

## Test cases

| # | Case | Expected result | Rule |
|---|---|---|---|
| 1 | A function of 51 lines | The `size` check fails | ENG-1.3 |
| 2 | `unsafe` in a crate not listed in TEC-3, or a block without `// SAFETY:` | The `unsafe` check fails | ENG-1.2 |
| 3 | A dependency absent from `deny.toml` | The `dependencies` check fails | ENG-1.5 |
| 4 | A key present in the English catalog and missing in the Spanish one | The `messages` check fails | ENG-1.9 |
| 5 | A literal color in a console component | The `tokens` check fails | ENG-1.12 |
| 6 | A console screen with a button without an accessible name | The `accessibility` check fails | ENG-1.13 |
| 7 | The recovery key passed to a log call | The `secrets` test fails | ENG-1.15 |
