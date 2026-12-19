"""Check `fuzz` (TST-2): every fuzz target under `fuzz/` runs its time budget of 60 seconds.

A target is a file `fuzz/fuzz_targets/<name>.rs`, as `cargo fuzz` lays them out; its committed
corpus is `fuzz/corpus/<name>/`. Targets run one after the other, in byte order of their names,
with `cargo fuzz run`. `cargo fuzz` builds with sanitizer flags that only a nightly compiler
accepts; `RUSTC_BOOTSTRAP=1` lets the pinned stable toolchain of `rust-toolchain.toml` build
them, so that no unpinned nightly enters CI. With no target it prints `ok fuzz: 0 targets`.
"""

import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)

CHECK = "fuzz"
SECONDS_PER_TARGET = 60
TARGETS = pathlib.Path("fuzz/fuzz_targets")
DETAIL_LINES = 20


def targets(root):
    """The names of the fuzz targets, in byte order."""
    directory = root / TARGETS
    return sorted(path.stem for path in directory.glob("*.rs")) if directory.is_dir() else []


def command(target):
    """The command that runs one target for its time budget."""
    return ["cargo", "fuzz", "run", "--fuzz-dir=fuzz", target, "--", f"-max_total_time={SECONDS_PER_TARGET}"]


def subprocess_runner(root):
    """A runner of commands in `root`: it returns the exit status and the combined output."""

    def run(arguments):
        environment = {**os.environ, "RUSTC_BOOTSTRAP": "1"}
        completed = subprocess.run(
            arguments, cwd=root, env=environment, capture_output=True, text=True, encoding="utf-8", check=False
        )
        return completed.returncode, completed.stdout + completed.stderr

    return run


def run_all(root, runner, stream=None):
    """Run every target with `runner`; print one line, and the detail only of what fails."""
    stream = sys.stdout if stream is None else stream
    names = targets(root)
    problems = []
    for name in names:
        status, output = runner(command(name))
        if status != 0:
            detail = "\n    ".join(output.strip().splitlines()[-DETAIL_LINES:])
            problems.append(f"{name}: {detail}")
    if problems:
        return repository.report(CHECK, problems, stream)
    print(f"ok {CHECK}: {len(names)} targets", file=stream)
    return 0


def main():
    root = pathlib.Path(".")
    return run_all(root, subprocess_runner(root))


if __name__ == "__main__":
    sys.exit(main())
