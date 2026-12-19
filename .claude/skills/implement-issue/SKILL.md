---
name: implement-issue
description: Implement one GitHub issue of this repository labeled impl, from reading the issue to opening the pull request. Use when asked to implement, work on or fix an issue.
---

# Implement an issue

GitHub GraphQL is not available in cloud sessions: use the REST API through `gh api` only.
Write no text between tool calls (FLU-13).

1. Read the issue: `gh api repos/{owner}/{repo}/issues/<number>`. It must carry the label
   `impl` and list "Rule IDs", "Read" and "Files". If one is missing, comment on the issue and
   stop.
2. Read `spec/02-principles.md` once, then only the files under "Read". Open `spec/INDEX.md`
   only to locate a rule you were not given.
3. If an issue under "Depends on" is not merged, comment on the issue and stop.
4. Create the branch `issue-<number>-<short-name>` from the latest `main` (FLU-3.3).
5. Write the tests first: one test per rule ID, whose name contains the identifier
   (`dlv_3_2_…`), and one test per row of every "Test cases" table the issue covers (TST-1.2).
   Run them and see them fail.
6. Implement only what the rules define. A doubt about anything observable (a result, an error
   code, a contract field, a text a person reads, security, determinism) is a `spec-defect`
   issue: open it with the template, link it from the issue, and stop (FLU-7).
7. Change only the files under "Files". If another file must change, comment on the issue and
   stop.
8. Run `just check` until every line passes. Never weaken a check.
9. Commit with Conventional Commits and the issue number, each commit with the
   `Co-Authored-By` trailer (FLU-3.4). A refactor and a behavior change never share a commit.
10. Push with `git push -u origin <branch>`.
11. Open the pull request with the template, every section filled in, including every rule ID
    covered and every decision invisible from outside with its reason:
    `gh api repos/{owner}/{repo}/pulls -X POST -f head=<branch> -f base=main -f title=<title> -F body=@<file>`.
12. Subscribe to the activity of the pull request. Answer review with new commits, naming what
    changed and in which commit. Never rebase, amend or force-push.
13. Never merge, approve or tag. End with one line: `PR: <link>`, or
    `Blocked: <link to the issue comment>`.
