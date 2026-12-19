"""Check `co-author` (FLU-3.4): every commit of the branch carries a `Co-Authored-By` trailer
naming the AI.

Every commit of an `issue-` or `spec/` branch is made by an agent session (FLU-2), so every
commit of the branch is checked; merge commits are not, because they author no change. The
trailer is a line `Co-Authored-By: <name> <<address>>` in the last paragraph of the message,
with the key in any letter case, as git reads trailers. On `main` there is no branch commit to
check, so it passes.
"""

import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import branch  # noqa: E402  (the directory of the checks is added just above)
import repository  # noqa: E402

CHECK = "co-author"
TRAILER = re.compile(r"^co-authored-by: *\S.*<[^<>\s]+>$", re.IGNORECASE)


def has_trailer(message):
    """Whether the last paragraph of a commit message holds a `Co-Authored-By` trailer."""
    paragraphs = [part for part in re.split(r"\n\s*\n", message.strip()) if part.strip()]
    if len(paragraphs) < 2:
        return False
    return any(TRAILER.match(line.strip()) for line in paragraphs[-1].splitlines())


def problems(commits):
    """One problem per commit, given as (hash, message), that has no trailer."""
    return [f"no Co-Authored-By trailer: {commit[:12]}" for commit, message in commits if not has_trailer(message)]


def collect():
    if branch.kind(repository.branch_name()) == "main":
        return []
    return problems(repository.commit_messages())


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
