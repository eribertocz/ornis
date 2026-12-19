"""Check `scope` (FLU-5.3): a `spec/` branch changes only the specification scope, and an
`issue-` branch only files outside it.

The scope is read from `.github/specification-scope.txt`: one entry per line; an entry ending
with "/" covers a directory and everything below it, any other entry exactly one file; blank
lines and lines starting with "#" are ignored. The changed files are those of the branch against
the merge base with its base branch. On `main` there is no change to compare, so it passes.
"""

import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import branch  # noqa: E402  (the directory of the checks is added just above)
import repository  # noqa: E402

CHECK = "scope"
SCOPE_FILE = pathlib.Path(".github/specification-scope.txt")


def parse_scope(text):
    """The entries of a specification scope file."""
    entries = []
    for line in text.splitlines():
        entry = line.strip()
        if entry and not entry.startswith("#"):
            entries.append(entry)
    return entries


def in_scope(path, entries):
    """Whether a repository path is inside the specification scope."""
    return any(path.startswith(entry) if entry.endswith("/") else path == entry for entry in entries)


def problems(name, changed, entries):
    """The problems of a change: every file on the wrong side of the scope for its branch."""
    branch_kind = branch.kind(name)
    if branch_kind == "spec":
        return [f"outside the specification scope: {path}" for path in changed if not in_scope(path, entries)]
    if branch_kind == "impl":
        return [f"inside the specification scope: {path}" for path in changed if in_scope(path, entries)]
    if branch_kind == "main":
        return []
    return [f"branch {name!r} is neither an issue- nor a spec/ branch"]


def collect():
    entries = parse_scope(SCOPE_FILE.read_text(encoding="utf-8"))
    name = repository.branch_name()
    changed = [] if branch.kind(name) == "main" else repository.changed_files()
    return problems(name, changed, entries)


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
