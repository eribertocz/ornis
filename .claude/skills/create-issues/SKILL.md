---
name: create-issues
description: File the implementation issues of one roadmap version from the merged specification. Use when asked to create the issues of a version.
---

# Create the issues of a version

1. Check that every neighbor version the version needs is published and passes the delivery
   check (RDM-2.7). If one is missing, tell the maintainer and stop.
2. Check that every rule the version covers is merged on `main` (FLU-4.2).
3. Split the rules into issues of one responsibility each, small enough for one session and
   one pull request (FLU-3.5). Order them by dependency; mark what runs in parallel.
4. Fill in the template `.github/ISSUE_TEMPLATE/implementation.md` for each: version and file,
   rule IDs, the exact files to read and nothing more, acceptance criteria by test, out of
   scope, depends on, parallel with, and every file the pull request may change.
5. Write `spec/coverage/<version>.md`: every rule of the version with its verification kind
   (TST-1.2), in a specification pull request.
6. Create each issue with the label `impl`:
   `gh api repos/{owner}/{repo}/issues -X POST -f title=<title> -F body=@<file> -f "labels[]=impl"`.
7. Update `spec/status.md` and `.claude/handoff.md` (FLU-14.5).
