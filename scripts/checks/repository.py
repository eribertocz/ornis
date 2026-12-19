"""Shared helpers of the repository checks: the git context of the change and the report.

Every check runs from the repository root with `python3 -I scripts/checks/<check>.py`. In GitHub
Actions the branch and the base come from the variables the runner sets; locally the branch is
the current one and the base is `origin/main`, or `main` when there is no remote.
"""

import os
import subprocess
import sys

DEFAULT_BASE = "main"


def git(arguments, root="."):
    """Run git in `root` and return its standard output, without the trailing newline."""
    completed = subprocess.run(
        ["git", *arguments], cwd=root, capture_output=True, text=True, encoding="utf-8", check=False
    )
    if completed.returncode != 0:
        raise RuntimeError(f"git {' '.join(arguments)}: {completed.stderr.strip()}")
    return completed.stdout.rstrip("\n")


def branch_name(environment=None, root="."):
    """The name of the branch under check: the head of the pull request in CI, else the current one."""
    environment = os.environ if environment is None else environment
    for variable in ("GITHUB_HEAD_REF", "GITHUB_REF_NAME"):
        if environment.get(variable):
            return environment[variable]
    return git(["rev-parse", "--abbrev-ref", "HEAD"], root)


def base_reference(environment=None, root="."):
    """The commit the change started from: the merge base of the base branch and HEAD."""
    environment = os.environ if environment is None else environment
    base = environment.get("GITHUB_BASE_REF") or DEFAULT_BASE
    for candidate in (f"origin/{base}", base):
        try:
            return git(["merge-base", candidate, "HEAD"], root)
        except RuntimeError:
            continue
    raise RuntimeError(f"no base branch found: origin/{base} or {base}")


def changed_files(root=".", environment=None):
    """Every path the change adds, modifies or deletes against its base, in byte order."""
    base = base_reference(environment, root)
    output = git(["diff", "--name-only", "--no-renames", base, "HEAD"], root)
    return sorted(line for line in output.splitlines() if line)


def commit_messages(root=".", environment=None):
    """The (commit, message) pairs of the change, oldest first, merge commits excluded."""
    base = base_reference(environment, root)
    output = git(["log", "--reverse", "--no-merges", "--format=%H%x00%B%x00", f"{base}..HEAD"], root)
    fields = output.split("\x00")
    pairs = []
    for index in range(0, len(fields) - 1, 2):
        pairs.append((fields[index].strip(), fields[index + 1].strip()))
    return pairs


def report(check, problems, stream=None):
    """Print `ok <check>` or `failed <check>` and one line per problem; return the exit status."""
    stream = sys.stdout if stream is None else stream
    if not problems:
        print(f"ok {check}", file=stream)
        return 0
    print(f"failed {check}", file=stream)
    for problem in problems:
        print(f"  {problem}", file=stream)
    return 1


def run(check, collect, stream=None):
    """Run `collect()` for the problems of a check and report them; an error is a failure."""
    try:
        problems = collect()
    except (RuntimeError, OSError, ValueError) as error:
        problems = [str(error)]
    return report(check, problems, stream)
