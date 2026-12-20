"""Check `glibc` (CIN-1, DLV-2.3): no Linux program of `ornis` needs a glibc symbol above 2.34,
and every macOS program runs on macOS 14.

Usage: `python3 -I scripts/release/glibc.py <platform> <program>...`.

A Linux program is read with `objdump -p`: its version references name the glibc versions it
needs; a statically linked program has none. A macOS program is read with `otool -l`: the
`minos` of its `LC_BUILD_VERSION` is the oldest macOS it runs on. Any other platform passes.
"""

import pathlib
import re
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import platforms  # noqa: E402  (the directory of the release scripts is added just above)

CHECK = "glibc"
NEWEST_GLIBC = (2, 34)
OLDEST_MACOS = (14, 0)
GLIBC_VERSION = re.compile(r"\bGLIBC_([0-9]+)\.([0-9]+)(?:\.([0-9]+))?\b")
MINIMUM_SYSTEM = re.compile(r"^\s*minos\s+([0-9]+)\.([0-9]+)", re.M)


def glibc_versions(private_headers):
    """Every glibc version a program needs, from the text of `objdump -p`, sorted."""
    return sorted({(int(major), int(minor)) for major, minor, _ in GLIBC_VERSION.findall(private_headers)})


def glibc_problems(name, private_headers):
    """The problems of one Linux program: each glibc version above 2.34 it needs."""
    return [
        f"{name} needs GLIBC_{major}.{minor}, above {NEWEST_GLIBC[0]}.{NEWEST_GLIBC[1]}"
        for major, minor in glibc_versions(private_headers)
        if (major, minor) > NEWEST_GLIBC
    ]


def macos_problems(name, load_commands):
    """The problems of one macOS program: no `minos`, or one above macOS 14."""
    found = MINIMUM_SYSTEM.findall(load_commands)
    if not found:
        return [f"{name} declares no minimum macOS version"]
    return [
        f"{name} needs macOS {major}.{minor}, above {OLDEST_MACOS[0]}.{OLDEST_MACOS[1]}"
        for major, minor in found
        if (int(major), int(minor)) > OLDEST_MACOS
    ]


def problems(platform, programs, run=subprocess.run):
    """The problems of the programs of one platform."""
    found = []
    for program in programs:
        name = pathlib.Path(program).name
        if platform.is_linux:
            text = run(["objdump", "-p", str(program)], check=True, capture_output=True, text=True).stdout
            found.extend(glibc_problems(name, text))
        elif platform.is_macos:
            text = run(["otool", "-l", str(program)], check=True, capture_output=True, text=True).stdout
            found.extend(macos_problems(name, text))
    return found


def main(arguments):
    """Prints `ok glibc`, or `failed glibc` and each problem."""
    if len(arguments) < 2:
        print(__doc__.strip().splitlines()[3], file=sys.stderr)
        return 2
    found = problems(platforms.platform(arguments[0]), arguments[1:])
    print(f"failed {CHECK}" if found else f"ok {CHECK}")
    for problem in found:
        print(f"  {problem}")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
