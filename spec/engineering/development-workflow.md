# Development workflow

## Purpose

Who does what in this repository, how the agent sessions are kept apart, how issues and pull
requests are written and reviewed, how `ornis` asks things of the modules, and who merges, tags
and releases. It follows the practice of the module repositories, adapted to an integrator.

## Depends on

[`continuous-integration.md`](continuous-integration.md), [`standards.md`](standards.md),
[`../02-principles.md`](../02-principles.md).

## FLU-1 Roles

| Role | Who | Responsibility |
|---|---|---|
| **Maintainer** | Eriberto (a human) | Approves the specification, merges pull requests, creates tags and releases, configures the repository, carries requests to the modules. The final authority |
| **Specification author** | A Claude cloud session in this repository | Writes and corrects this specification, drafts the requests to the modules, turns tasks into issues, reviews every implementation pull request. Never writes implementation code |
| **Implementer** | A Claude cloud session, one per issue | Implements one issue: branch, commits, push and pull request |
| **Module specification authors** | The specification sessions of Mergus, Menura, Accipiter, Ceyx and Nucifraga | Receive the requests of `ornis` through the maintainer and adopt C6 in their own specifications |

- **FLU-1.0.** **One point of contact.** The maintainer talks only with the specification
  author. Implementers never address the maintainer: they write in their issue and their pull
  request, for the specification author.
- **FLU-1.1.** The specification author talks with the maintainer in Spanish, in short and plain
  messages, with everyday comparisons, and never asks the maintainer to run a command. Everything
  inside the repository stays in English (FLU-10).

## FLU-2 Who does what

| Action | Maintainer | Specification author | Implementer |
|---|---|---|---|
| Change the specification | Approves by merging | Yes, by pull request from `spec/<topic>` | No; reports defects as an issue |
| Create issues in this repository | Yes | Yes | Only to report a defect |
| Write in a module's repository | Decides on requests with the module's specification author | Only request issues and their comments (FLU-8.1) | **Never** |
| Review a pull request | Decides, with the author's report | Reviews every implementation pull request | Answers the review |
| Merge an implementation pull request | Yes | Only by FLU-6.4 | No (denied) |
| Merge a specification pull request, tag, release, change settings | **Only the maintainer** | No (denied) | No (denied) |

## FLU-3 Repository rules

- **FLU-3.1.** `main` is protected: no direct push, pull request required, required checks green,
  no force push, no deletion. Tags are protected: only the maintainer creates them.
- **FLU-3.2.** Only "Squash and merge" is allowed, and the branch is deleted on merge.
- **FLU-3.3.** Branch names: `issue-<number>-<short-name>` (implementation) and `spec/<topic>`
  (specification). Any other name fails CI.
- **FLU-3.4.** Commits follow Conventional Commits with the issue number:
  `feat(check): verify the release sheet (#12)`. Types: `feat`, `fix`, `test`, `docs`,
  `refactor`, `chore`, `ci`. Every commit made by an agent carries a `Co-Authored-By` trailer
  naming the AI.
- **FLU-3.5.** One issue produces one pull request. A pull request changes only what its issue
  asks for.
- **FLU-3.6.** After review starts, responses are new commits; history is never rewritten.

## FLU-4 Format of an implementation issue

Every implementation issue contains, in English: the version and specification file it
implements; the rule identifiers it covers; **Read**: the exact files to read; executable
acceptance criteria; what is out of scope; **Depends on** and **Parallel with**; **Files**: every
file the pull request may change.

- **FLU-4.1.** Every issue carries exactly one of the labels `spec` or `impl`. Other labels
  (`spec-defect`, `cross-module`, `request`) describe it and never assign it.
- **FLU-4.2.** An implementation issue is not created until the rules it covers are merged.
- **FLU-4.3.** **One area per issue** [Maintainer, decision 46]. Implementation issues are cut by
  type of work, one area each (for example: signatures, archives, storage, identity), neither
  tiny nor huge. Each issue is one session and one pull request, so one round of CI, and the
  implementer keeps the context of one kind of work. Small pieces of the same area go into one
  issue. An area is split only when it would not fit in one review.
- **FLU-4.4.** **Files checked first.** Before opening an issue, the specification author checks
  every file the work will touch, tests, workflows, `justfile` and checks included, and lists
  them under **Files**, so that no session is blocked by a missing file.
- **FLU-4.5.** **One at a time** [Maintainer, decision 45]. One implementation session works at a
  time, and one pull request waits for the maintainer at a time. The next issue starts when the
  previous pull request is merged.

## FLU-5 Separation between sessions

- **FLU-5.1.** No direct write to `main` (FLU-3.1), enforced by GitHub.
- **FLU-5.2.** The committed `.claude/settings.json` denies agents the commands that merge,
  approve, tag, release, push to `main`, force push, delete remote branches, change repository
  settings or call the GitHub API for any of those.
- **FLU-5.3.** A `spec/` branch changes only files inside the specification scope, and an
  `issue-` branch only files outside it. Enforced by CI with
  `.github/specification-scope.txt`.
- **FLU-5.4.** The specification scope is `spec/`, `AGENTS.md`, `CLAUDE.md`, `README.md`, `.claude/`,
  `.github/ISSUE_TEMPLATE/`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/CODEOWNERS`,
  `.github/specification-scope.txt` and `scripts/build_index.py`.
- **FLU-5.5.** Sessions are cloud sessions started in this repository, because only those apply
  `.claude/settings.json` from the first command.
- **FLU-5.6.** **A limit, stated plainly.** FLU-5.2 is a tool guard, not a sandbox. That is why
  `AGENTS.md` forbids working around a denied command by any means, why the specification author
  reviews every pull request, and why the one merge left to it, FLU-6.4, goes through a program that checks its conditions.
- **FLU-5.7.** Agents run with the maintainer's GitHub account, which can write to the module
  repositories. Writing there only issues and comments is a rule of `AGENTS.md` and of
  review (FLU-8.1), not a permission GitHub enforces.
- **FLU-5.8.** If an agent is denied a command or a tool, it stops and reports it. Nobody reaches
  the same result through another command, another tool or a program of their own. The program of
  FLU-6.4, approved by the maintainer, is the one exception, and only for its own purpose.

## FLU-6 Review of a pull request

- **FLU-6.1.** The specification author reviews every implementation pull request: every rule of
  the issue has passing tests; only the issue's files change; standards; security (no factory
  secret, nothing shown that must stay hidden, nothing installed unverified); determinism;
  language; no invented behavior. It posts one comment with findings by severity: blocking,
  should fix, note. It never approves, and merges only by FLU-6.4.
- **FLU-6.2.** The maintainer reads the pull request and that comment, and merges if satisfied.
- **FLU-6.4.** **Reviewed merge** [Maintainer, decision 63]. The specification author may merge an
  implementation pull request with `scripts/merge_reviewed.py <number>`, and with nothing else. The program
  asks GitHub itself, trusts no argument but the number, and merges, by squash and for the exact commit
  that it checked, only when all of this holds:
  1. the branch is `issue-<number>-<name>` of this repository, its base is `main`, and it is neither a draft nor in conflict;
  2. every check of that commit ended well or was skipped by its own condition, the check `check` among
     them, and none is missing nor pending;
  3. the last review comment of FLU-6.1 names that exact commit and has the line `Blocking: none`;
  4. no file of the specification scope, `deny.toml`, `browser-dependencies.toml`, `size-exceptions.toml`,
     `.github/` nor the program itself changes;
  5. the variable `REVIEWED_MERGE` of the repository, which only the maintainer changes, is `on`.

  Otherwise it changes nothing, says which condition failed, and the maintainer decides. Each merge leaves
  a comment with the commit and the review. The specification author never merges code that it
  wrote, and tells the maintainer of each merge in one line.
- **FLU-6.5.** Until that program is on `main`, only the maintainer merges.
- **FLU-6.3.** A specification pull request that changes C6 or the compatibility table carries the
  label `cross-module`, and its requests to the modules are prepared in the same pull request.

## FLU-7 Doubts of the implementer

- **FLU-7.1.** What is invisible from outside (private names, internal structures, test
  organization) is decided by the implementer and explained in the pull request.
- **FLU-7.2.** What is observable (a result, a finding code or its order, a contract field, a text
  a person reads, a step a person takes, security, determinism) is never decided in code: the
  implementer opens a `spec-defect` issue and waits for the specification author.

## FLU-8 Relation with the modules

- **FLU-8.1.** **Requests** [Maintainer, decision 41]. The specification author of `ornis` opens
  each request as one issue in the module's repository, in English, titled `ornis request:
  <subject>`, with: what is needed and why, the rules of `ornis` that wait for it (OPEN-n), the
  version of `ornis` that needs it, and a recommendation. The text is also kept in
  `spec/requests/`. In a module's repository, `ornis` only opens issues and comments on them: it
  never pushes a branch, opens a pull request or changes a file there. The module's
  specification session decides; its answer is read on that issue and recorded in
  `spec/requests/` and `platform/open-requests.md`.
- **FLU-8.2.** `ornis` depends only on what the modules published: releases, release sheets,
  contracts and examples. Never on their internal code or an unmerged branch.
- **FLU-8.3.** A module release that affects `ornis` enters as an issue in this repository, with
  the label `cross-module`.

- **FLU-8.4.** **Check the real releases before each version.** At the start of each version of
  `ornis`, the specification author first writes the version's dependency list: which module
  repositories it depends on and the exact version it needs of each, checked against what the
  modules' specifications and roadmaps say today, not against an older copy of the `ornis`
  roadmap. Before the issues of the version are created, and again before its implementation
  starts, the specification author checks in the module repositories that every module version the roadmap requires for it is
  published as a tagged release (never an unmerged branch) and passes `ornis-delivery check`.
  The check, with its date and the releases checked, is written in the version's tracking issue.
  If one is missing, the version waits and the specification author tells the maintainer, with a
  recommendation.

## FLU-9 Repository configuration

- **FLU-9.1.** The GitHub settings of FLU-3 are made by the maintainer in the GitHub web pages.
  The specification author writes them as a short, numbered list of screens and buttons, with no
  command, and never asks the maintainer to run anything.
- **FLU-9.2.** An implementation pull request MUST NOT weaken a check: disable a lint, skip a
  test, widen a list or add a size exception.
- **FLU-9.3.** `CODEOWNERS` assigns the whole repository to the maintainer.

## FLU-10 Language

- **FLU-10.1.** English is the only language of the repository, whatever the language of the
  conversation with the maintainer.
- **FLU-10.2.** No commercial business intelligence product, and no product that competes with
  Ornis or a module, is named in the repository.

## FLU-11 Who decides what

- **FLU-11.1.** **Technical** decisions are taken by the specification author and recorded in
  `spec/decisions/` with their reason: formats, defaults, tools, structure.
- **FLU-11.2.** The maintainer decides **product, scope, risk and cost**: what is promised to a
  customer, which platforms are supported, commitments with a deadline, accepting a risk, and
  changing something the maintainer approved.
- **FLU-11.3.** Every consultation of the maintainer gives: the problem in one sentence; the
  options with their consequences; the recommended option and why; and what happens if nothing
  is decided.
- **FLU-11.4.** Without an answer, the specification author does not decide in the maintainer's
  place; the rule keeps the mark [Maintainer] and work continues on what does not depend on it.

## FLU-12 Follow-up by the specification author

- **FLU-12.1.** The specification author follows the repository without being asked: issues,
  pull requests, CI results and merges; and the published releases of the modules, to rerun the
  delivery check (DLV-14.9).
- **FLU-12.2.** It subscribes to every open pull request and sweeps the repository at the start of
  every turn; a periodic check of the session is created only with the maintainer's permission.
- **FLU-12.3.** It starts one implementation session per issue, with everything the session needs
  in its first message, and archives it when its pull request is merged or the issue closed.
- **FLU-12.4.** It keeps a short status of the project in `spec/status.md` [Default], so the
  maintainer sees at a glance what is in progress, what waits for him and what is blocked.

## FLU-13 Economy of implementation sessions

- **FLU-13.1.** The implementer writes no text between tool calls and ends with one line:
  `PR: <link>` or `Blocked: <link>`.
- **FLU-13.2.** Decisions go in the pull request; questions in the issue; explanations of the code
  in its documentation.
- **FLU-13.3.** It reads only `AGENTS.md`, the principles and the files under "Read" of its issue.
- **FLU-13.4.** No subagents and no web searches, unless the issue says so.

## FLU-14 Handing over between versions

- **FLU-14.1.** **Every version starts from a clean session.** The specification author starts
  each version in a new session that knows nothing but what the repository holds. Nothing that
  matters may live only in a conversation or outside the repository.
- **FLU-14.2.** **The hand-over file.** `.claude/handoff.md` is the hand-over, and
  `.claude/lessons.md` holds how the specification author works and every lesson of the work. A
  lesson is written the day it is found, as a rule for the next issues.
- **FLU-14.3.** **Closing a version.** When the maintainer has pushed the release tag of a
  version, and before anything of the next one starts, the specification author
  [Maintainer, decision 52]:
  1. checks that the tag and its release exist; if not, it stops;
  2. specifies the next version and creates its issues (FLU-14.7);
  3. closes everything: no implementation session still working, no pull request left open
     without a reason written in the hand-over, and every scheduled task it created deleted;
  4. rewrites `.claude/handoff.md` completely, in at most one page, with exactly these sections:
     - `## Released`: the version, its tag, its date and its row of the compatibility table;
     - `## Next version`: its row of RDM-1, its dates of implementation, of freeze and of the
       tag (RDM-4.5, RDM-4.11, moved earlier by RDM-4.12), and its issues in the order they
       run, each with its number and its area;
     - `## Neighbors`: the table of RDM-2.2, read again that day from the published releases,
       and the link of the dependency board (DEP-1);
     - `## Open items`: every open issue and pull request, each with its number and one line on
       what it waits for;
     - `## Requests to modules`: each request sent, to which module, when, and its answer or
       "no answer yet";
     - `## Decisions`: the decisions of the maintainer since the last hand-over, each with its
       number and one line;
     - `## Decisions pending`: what the maintainer was asked and has not answered, each with
       the recommendation given;
     - `## To verify`: every point the specification marks as not yet proven;
  5. adds to `.claude/lessons.md` what the version taught (FLU-14.8);
  6. writes into `AGENTS.md` or the specification every rule the maintainer gave in
     conversation that the repository lacks;
  7. opens one specification pull request with all of it, on `spec/handoff-<version in words>`.
     The maintainer merges it before starting the next session.
- **FLU-14.4.** **Resuming.** The new session reads, in this order: `AGENTS.md`,
  `.claude/handoff.md`, `.claude/lessons.md`, `spec/README.md`, the roadmap, the rule scope of
  the version and the files it names. Then it does the session start of RDM-2.2. It reads the
  decisions log only for a reason it cannot find in the rules.
- **FLU-14.5.** **During a version.** The specification author keeps `.claude/handoff.md`
  current at the end of every working session, so that a session that ends without warning
  loses nothing.
- **FLU-14.6.** The hand-over never holds a secret, and never a neighbor version written from
  memory (RDM-2.6).
- **FLU-14.7.** **The next version ready.** The specification author that closes a version
  leaves the next one specified: its rules written, and its issues created by area and type of
  work, medium or large, never small (FLU-4.3), each with every file checked (FLU-4.4), so
  that the version has few pull requests and few waits for CI [Maintainer, decision 52]. A
  roadmap rule that holds the issues of a version back (RDM-3.4) wins: its rules are written,
  and its issues are created when that rule allows.
- **FLU-14.8.** **The recipe.** `.claude/lessons.md` is kept and grows: it is never rewritten
  whole, and a lesson leaves it only when it no longer holds. It holds, each as one rule:
  - what made the work faster and the good practices the session applied;
  - every mistake made, with how to avoid it;
  - how the specification author works with implementation sessions and with the maintainer;
  - the economy of tokens: what not to read and what not to repeat (FLU-13);
  - optionally, what is particular to this repository.
- **FLU-14.9.** **The next author reviews, never redoes.** The new specification author knows
  that the version is already specified. It reads the hand-over, the recipe and `AGENTS.md`,
  reviews the specification and the issues, fixes the gaps it finds, and starts. It does not
  redo what is done.
- **FLU-14.10.** **One place.** The hand-over is only in `.claude/handoff.md` and the recipe only
  in `.claude/lessons.md`. A rule or file that says the same elsewhere is moved into them and
  removed, so that there is one place to look.

