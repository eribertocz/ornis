"""Runs `scripts/build_index.py --check` for the `index` and `references` checks."""

import pathlib
import subprocess
import sys

SCRIPT = pathlib.Path(__file__).resolve().parent.parent / "build_index.py"
REFERENCE_PREFIX = "not defined: "


def run_check(root="."):
    """The problem lines `build_index.py --check` prints in `root`, without its summary line.

    A failing run that prints no problem line is reported as one problem, with its error output.
    """
    completed = subprocess.run(
        [sys.executable, "-I", str(SCRIPT), "--check"],
        cwd=root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        check=False,
    )
    lines = [line for line in completed.stdout.splitlines() if line.strip()]
    problems = lines[:-1] if lines else []
    if completed.returncode != 0 and not problems:
        detail = completed.stderr.strip().splitlines()
        problems = [f"build_index.py failed: {detail[-1] if detail else 'no output'}"]
    return problems


def is_reference(line):
    """Whether a problem line reports a cited identifier that is not defined."""
    return line.startswith(REFERENCE_PREFIX)
