"""Check `branch` (FLU-3.3): the branch name is `issue-<number>-<short-name>` or `spec/<topic>`.

The short name and the topic are lowercase words of letters and digits joined by hyphens.
`main` passes: it is the branch CI runs on after a merge, and it has no pull request.
"""

import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)

CHECK = "branch"
WORDS = r"[a-z0-9]+(?:-[a-z0-9]+)*"
IMPLEMENTATION = re.compile(rf"issue-[1-9][0-9]*-{WORDS}")
SPECIFICATION = re.compile(rf"spec/{WORDS}")
MAIN = repository.DEFAULT_BASE


def kind(name):
    """`impl`, `spec` or `main` for a valid branch name, `None` for any other name."""
    if IMPLEMENTATION.fullmatch(name):
        return "impl"
    if SPECIFICATION.fullmatch(name):
        return "spec"
    if name == MAIN:
        return "main"
    return None


def problems(name):
    """The problems of a branch name: empty when it has the form of FLU-3.3."""
    if kind(name) is None:
        return [f"branch {name!r} is neither issue-<number>-<short-name> nor spec/<topic>"]
    return []


def main():
    return repository.run(CHECK, lambda: problems(repository.branch_name()))


if __name__ == "__main__":
    sys.exit(main())
