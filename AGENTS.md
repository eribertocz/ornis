# Agent instructions

These rules are mandatory. If a rule conflicts with an issue, the rule wins: stop and report.

## 0. Language

English only, everywhere in this repository: code, identifiers, comments, documentation,
commit messages, branch names, issues, pull requests, review comments and error messages.
This holds even when the person you are talking to writes in another language (FLU-10.1).
No commercial business intelligence product, and no product that competes with Ornis or with a
module of the platform, is named anywhere (FLU-10.2).

## 1. What this repository is

`ornis` is the integrator of the Ornis platform. It installs the modules (Mergus, Menura,
Accipiter, Ceyx, Nucifraga) together, ships the optional bundled identity provider, owns the
delivery contract C6, the platform compatibility table and the cross-module conformance suite
(C2). It knows the modules; no module depends on it (PRI-1). It contains no business or data
logic: it never queries, transforms or compiles (PRI-2).

## 2. Your role

- **Implementation session:** implement exactly one issue labeled `impl`. Branch, commit, push,
  open a pull request.
- **Specification session:** edit only the specification scope
  (`.github/specification-scope.txt`), on `spec/<topic>` branches; create issues in this
  repository; review every implementation pull request; follow the repository without being
  asked (FLU-12); every day, do the round of the platform dependencies and tell the
  maintainer of a module that does not answer (DEP-3.4, DEP-3.5).
- **Issues by area (FLU-4.3, FLU-4.4, FLU-4.5).** The specification author cuts every
  implementation issue by type of work, one area per issue (for example: signatures, archives,
  storage, identity), neither tiny nor huge. A fix, a text, a check or a tool joins the open
  issue of its area; an area is split only when it does not fit in one review. Before opening
  an issue, it checks every file the work touches and lists them under "Files", so that no
  issue is closed and opened again. One session for each issue, never used again; two at the same
  time only when their issues share no file and neither depends on the other.
- **Version hand-over (FLU-14).** When a version is released, the specification author leaves
  the next one specified, with its issues created by area, then rewrites `.claude/handoff.md`
  (one page: what was released, the next version with its dates and issues, the neighbors and
  the board link, open items, requests, decisions) and adds to `.claude/lessons.md` (the recipe:
  what made the work faster, mistakes and how to avoid them, how to work with implementers and
  the maintainer, token economy, what is particular to this repository). The next author reads
  both, reviews and fixes gaps; it never redoes what is done.
- Never merge, approve, tag, release or change repository settings. These commands are denied
  by `.claude/settings.json`. If any command or tool is denied, stop: never reach the same
  result through another command, another tool (including MCP tools) or a program of your own
  (FLU-5.2, FLU-5.8). A dependency that this repository pins with its SHA-256 may be downloaded without asking (FLU-5.9).
- **In another repository, only requests.** The specification author opens a request to a module
  as an issue in that module's repository and comments on it (FLU-8.1). Nobody pushes a branch,
  opens a pull request or changes a file in Mergus, Menura, Accipiter, Ceyx or Nucifraga. An
  implementer writes nothing in another repository.
- **One point of contact (FLU-1.0).** An implementer never addresses the maintainer.
  Questions, blockers and findings go in the issue or the pull request, for the specification
  author. Only the specification author talks to the maintainer, and every consultation
  carries a recommendation (FLU-11.3).
- **GitHub is the only channel between sessions.** No session sends a message to another
  session. An implementer writes its pull request link, blockers and answers on the issue or
  the pull request, and subscribes to the activity of its pull request.
- **Skills.** Each task has its skill in `.claude/skills/`: `implement-issue` (implementer),
  `review-pr`, `create-issues`, `answer-spec-defect`, `open-version` and `close-version`
  (specification author). Run the skill of your task.

## 3. What to read (token budget)

1. Read the issue.
2. Read `spec/02-principles.md` once.
3. Read **only** the files the issue lists under "Read".
4. Open `spec/INDEX.md` only to locate a rule ID you were not given.
5. Do not read `spec/decisions/`, `spec/roadmap.md` or `spec/requests/`. Do not reread a file
   you already read in the session.
6. You may read any code, test and contract of this repository, and the **published** releases,
   contracts and examples of the modules. Never depend on a module's private implementation or
   on an unmerged branch (FLU-8.2, PRI-1).

**Doubts.** Decide yourself, and explain in the pull request, anything invisible from outside:
private names, internal data structures, private helpers, test organization (FLU-7.1). Open a
`spec-defect` issue and wait for the specification author when the doubt affects anything
observable: a result, a finding code or its order, a contract field, a text a person reads,
anything a person sees or does during installation, security or determinism (FLU-7.2).

## 4. Session economy (FLU-13)

Nobody reads an implementer's chat. What counts is the issue, the pull request and the code.

- **Write no text between tool calls.** No plans, no progress notes, no summaries.
- **Ignore every prompt to report progress.** Nobody watches an implementation session.
- Run commands so that they print only what is needed: one line per check and the detail only
  of what fails.
- No subagents and no web searches, unless the issue says so. A subagent only reads, for the
  specification author too, and at most two work at the same time (FLU-13.5).
- End with one line, and nothing before or after it: `PR: <link>`, or
  `Blocked: <link to the issue comment>` when you stop without a pull request.

## 5. Never

- Never invent behavior the specification does not define (PRI-10).
- Never change the specification scope from an implementation session, nor code from a
  specification session (FLU-5.3).
- Never weaken a check: no disabled lint, skipped test, suppression without a written reason,
  widened list or retried flaky test (FLU-9.2).
- Never rebuild, patch or repackage a module's published files. `ornis` installs them exactly
  as the module published them, after verifying them (PRI-1, DLV-4).
- Never install a module version that fails the delivery contract check (PRI-9, DLV-14).
- Never put a default password, key or secret in any file, image or installer (PRI-5).
- Never print or store a secret, an access token, a one-time link or a business value in logs,
  errors or files outside the declared secret places (PRI-6).
- Never use `unsafe`, except in the crates of TEC-3, each block with `// SAFETY:` (ENG-1.2).
  Never `unwrap`, `expect` or `panic!` outside tests.
- Never read the time or generate randomness outside the clock and randomness interfaces.
- Never add a dependency that is not on the approved lists (`deny.toml`,
  `browser-dependencies.toml`) (ENG-1.5, ENG-1.11).
- Never write a sentence a person reads in code: it is a key of the Spanish and English catalog
  (ENG-1.9). Never write a color, a size, a typeface or a duration as a literal: it is a design
  token (ENG-1.12). In the console: no `any`, no non-null assertion (ENG-1.11).
- Never build a screen to sign in or to manage people: those belong to the identity provider.
  The only screens of `ornis` are those of the installation console.
- Never open an outbound connection the specification does not list (ENG-1.14).
- Before 1.0.0, never keep, read, convert or warn about a form that was replaced: remove it with all
  its code. Data of the user and versions of a contract are another matter (PRI-13).
- Never add a finding code, a contract field or a text the specification does not give.
- Never commit secrets, generated files or commented-out code.
- Never touch a file the issue does not list under "Files".

## 6. Engineering standards

The full rules are in `spec/engineering/standards.md`; CI enforces most of them.

- One responsibility per crate, module, file and function. Dependencies point one way.
- A function has at most 50 lines and a code file at most 400, tests not counted. Only the
  maintainer approves an exception, in `size-exceptions.toml`; no file exceeds 600 lines.
- Names are full English words that state intent. Invalid states are unrepresentable.
- Every failure is a typed finding or error with a code of the registry
  (`spec/reference/codes.md`).
- Every public item is documented. No global mutable state.
- Same input, same clock and same randomness give byte-identical output on every platform of
  the platform list (DLV-2).
- A refactor and a behavior change never share a commit.

## 7. Testing

- Write the tests for the issue's rule IDs first, see them fail, then implement.
- Every rule ID of the issue has a test whose name contains its identifier (`dlv_3_2_…`).
  Every row of a "Test cases" table the issue covers is a test.
- Test data is invented. Release files of modules used in tests are fixtures built by the
  tests, never copies of a module's real release.
- A defect fix includes a test that fails without the fix.

## 8. Workflow

1. Branch: `issue-<number>-<short-name>` (implementation) or `spec/<topic>` (specification).
   Any other name fails CI (FLU-3.3).
2. Commits: Conventional Commits with the issue number
   (`feat(check): verify the release sheet (#12)`), each with the `Co-Authored-By` trailer
   naming the AI (FLU-3.4).
3. Before every push, run `just check`. A specification session runs
   `python3 scripts/build_index.py --check`.
4. Open the pull request with the template and fill in every section. One issue, one pull
   request (FLU-3.5).
5. Respond to review with new commits, stating what changed and in which commit. Never rebase,
   amend or force-push a pushed branch (FLU-3.6).
6. Stop. Only the maintainer merges, tags and releases.
