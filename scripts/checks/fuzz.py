"""Check `fuzz` (TST-2): every fuzz target under `fuzz/` runs its time budget of 60 seconds.

A target is a file `fuzz/fuzz_targets/<name>.rs`, as `cargo fuzz` lays them out; its committed
corpus is `fuzz/corpus/<name>/`. Targets run one after the other, in byte order of their names,
with `cargo fuzz run`. `cargo fuzz` builds with sanitizer flags that only a nightly compiler
accepts; `RUSTC_BOOTSTRAP=1` lets the pinned stable toolchain of `rust-toolchain.toml` build
them, so that no unpinned nightly enters CI. With no target it prints `ok fuzz: 0 targets`.

With `--part 2/3` it runs the second of three parts, which together are every target, each once: CI
runs them at the same time. Without it, it runs all of them.
"""

import argparse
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


def part(text):
    """The part that `text`, such as `2/3`, says: which one, and of how many."""
    which, separator, count = text.partition("/")
    if not (separator and which.isdecimal() and count.isdecimal() and 1 <= int(which) <= int(count)):
        raise argparse.ArgumentTypeError("a part is written as 2/3")
    return int(which), int(count)


def targets_of(names, chosen):
    """The targets among `names` of the part `chosen`: neighbours by name, which are often alike, go to different parts."""
    which, count = chosen
    return names[which - 1 :: count]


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


def run_all(root, runner, stream=None, chosen=(1, 1)):
    """Run every target of the part `chosen` with `runner`; print one line, and the detail only of what fails."""
    stream = sys.stdout if stream is None else stream
    names = targets_of(targets(root), chosen)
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
    parser = argparse.ArgumentParser(description="Run the fuzz targets, or one part of them.")
    parser.add_argument("--part", type=part, default=(1, 1), help="which part of how many, such as 2/3")
    chosen = parser.parse_args().part
    root = pathlib.Path(".")
    return run_all(root, subprocess_runner(root), chosen=chosen)


if __name__ == "__main__":
    sys.exit(main())
