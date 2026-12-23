---
name: review-pr
description: Review an implementation pull request against its issue and the specification, and post the findings as one comment. Use when a pull request is opened or updated, or when asked to review one.
---

# Review a pull request

GitHub GraphQL is not available in cloud sessions: use the REST API through `gh api` only.
Only the specification author reviews, and never a pull request it wrote code in.

1. Read the pull request, its files and its issue: `gh api repos/{owner}/{repo}/pulls/<number>`,
   `.../pulls/<number>/files`, `.../issues/<issue>`.
2. Read the specification files the issue lists under "Read".
3. Check, and record each finding with file and line (FLU-6.1):
   - **Traceability:** every rule ID of the issue has a passing test whose name contains it, and
     every row of the "Test cases" tables it covers is a test; no test claims a rule the code
     does not implement.
   - **Scope:** only the files under "Files" change; an `issue-` branch touches nothing of the
     specification scope (FLU-5.3).
   - **Behavior:** nothing the specification does not define; every doubt about observable
     behavior was raised as a `spec-defect` issue.
   - **Security:** `spec/security/threat-model.md`. Nothing installed or started before its
     verification (DLV-14); no factory secret; no token, password, link secret or key in logs,
     errors or addresses; no token reaches a piece; files written with the permissions of PRC;
     every untrusted parser has its fuzz target.
   - **Boundaries:** dependency direction and libraries behind their door
     (`spec/engineering/standards.md`); no module code imported, only published contracts;
     clock and randomness only through their interfaces.
   - **Standards:** sizes, names, typed errors with codes of `spec/reference/codes.md`, texts
     as catalog keys; no size exception added; no check weakened.
   - **Determinism:** no unordered iteration into output; reproducible build kept.
   - **Language:** everything in English; no competing product named.
4. Verify CI: `gh api repos/{owner}/{repo}/commits/<head-sha>/check-runs`.
5. Post one comment with
   `gh api repos/{owner}/{repo}/issues/<number>/comments -X POST -F body=@<file>`, listing
   findings by severity: blocking, should fix, note. Name the full commit reviewed and, when nothing blocks,
   write the line `Blocking: none` (FLU-6.4).
6. If CI is green and nothing is blocking, tell the maintainer in a short message, in plain
   Spanish, that the pull request is ready to merge, with your recommendation (FLU-6.2).
7. Never approve. Merge only with `python3 scripts/merge_reviewed.py <number>`, once it exists on `main`
   (FLU-6.4); if it refuses, tell the maintainer which condition failed.
