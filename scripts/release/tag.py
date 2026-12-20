"""The conditions of a tag before anything is built (CIN-2.3, step 1).

Usage:
  `python3 -I scripts/release/tag.py version` prints the version of `Cargo.toml`;
  `python3 -I scripts/release/tag.py verify <tag> <commit> <repository> <run>` fails unless the
  tag is `v<version>` of `Cargo.toml`, its commit is on `main`, and every check of that commit
  outside the run `<run>` of the release workflow is completed and green.
"""

import pathlib
import subprocess
import sys
import tomllib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import github  # noqa: E402  (the directory of the release scripts is added just above)

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
GREEN = ("success", "neutral", "skipped")


def cargo_version(root=ROOT):
    """The version of `[workspace.package]` in `Cargo.toml`."""
    return tomllib.loads((pathlib.Path(root) / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]


def tag_problems(tag, version):
    """The problem of a tag that is not `v<version>`."""
    return [] if tag == f"v{version}" else [f"the tag {tag} is not v{version}, the version of Cargo.toml"]


def is_on_main(commit, run=subprocess.run):
    """Whether the commit is `origin/main` or one of its ancestors."""
    return run(["git", "merge-base", "--is-ancestor", commit, "origin/main"], cwd=ROOT, check=False).returncode == 0


def check_problems(client, repository, commit, run_identifier):
    """The problems of the checks of a commit: none at all, or one not completed and green.

    The check runs of the release workflow's own run are left out: they are running now.
    """
    own_suite = client.get(f"/repos/{repository}/actions/runs/{run_identifier}")["check_suite_id"]
    runs = client.pages(f"/repos/{repository}/commits/{commit}/check-runs", key="check_runs")
    others = [run for run in runs if run["check_suite"]["id"] != own_suite]
    if not others:
        return [f"the commit {commit} has no check"]
    return [
        f"the check {run['name']} is {run['status']} {run.get('conclusion') or ''}".rstrip()
        for run in others
        if run["status"] != "completed" or run.get("conclusion") not in GREEN
    ]


def verify(tag, commit, repository, run_identifier, client=None, on_main=is_on_main):
    """Every problem of the tag; none when it may be released."""
    found = tag_problems(tag, cargo_version())
    if not on_main(commit):
        found.append(f"the commit {commit} is not on main")
    found.extend(check_problems(client or github.Client(), repository, commit, run_identifier))
    return found


def main(arguments):
    """Runs the command of the arguments."""
    if arguments == ["version"]:
        print(cargo_version())
        return 0
    if len(arguments) == 5 and arguments[0] == "verify":
        found = verify(*arguments[1:])
        for problem in found:
            print(problem, file=sys.stderr)
        return 1 if found else 0
    print(__doc__.strip(), file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
