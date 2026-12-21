"""Builds the programs of one platform of a release of `ornis`, reproducibly (CIN-2.3).

Usage: `python3 -I scripts/release/build.py <platform> <output directory>`.

First `ornis-sigstore`, with `-trimpath` and no build identifier (TEC-5.4), then
`ornis-delivery` and `ornis-practical-test` (PRT-2.1), with `--locked`, the build variable
`ORNIS_SIGSTORE_SHA256` set to the SHA-256 of that `ornis-sigstore`, and the paths of the machine
remapped, so that two builds of one commit in two directories are byte-identical (CIN-1,
`reproducible`). Every program is copied into the output directory under its name of DLV-3.6.
"""

import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import platforms  # noqa: E402  (the directory of the release scripts is added just above)

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
SIGSTORE_DIRECTORY = pathlib.PurePosixPath("tools/ornis-sigstore")
GO_VERSION = re.compile(r"^go (\S+)$", re.M)
FLAG_SEPARATOR = "\x1f"
RUST_PROGRAMS = ("ornis-delivery", "ornis-practical-test")


def sha256_of(path):
    """The lower-case hexadecimal SHA-256 of a file."""
    digest = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def go_toolchain(go_module_text):
    """The pinned toolchain of a `go.mod`, as `GOTOOLCHAIN` names it: `go1.27.5`."""
    found = GO_VERSION.search(go_module_text)
    if not found:
        raise ValueError("go.mod declares no go version")
    return "go" + found.group(1)


def sigstore_build(platform, output, toolchain):
    """The command and environment that build `ornis-sigstore` into the output directory."""
    program = pathlib.Path(output).resolve() / ("ornis-sigstore" + platform.program_suffix)
    command = ["go", "build", "-trimpath", "-buildvcs=true", "-ldflags=-buildid=", "-o", str(program), "."]
    environment = {
        "CGO_ENABLED": "0",
        "GOOS": platform.go_system,
        "GOARCH": platform.go_architecture,
        "GOTOOLCHAIN": toolchain,
    }
    return command, environment


def delivery_build(platform, sigstore_sha256, root, cargo_home):
    """The command and environment that build the Rust programs for the platform."""
    flags = [f"--remap-path-prefix={root}=/ornis", f"--remap-path-prefix={cargo_home}=/cargo"]
    if platform.go_system == "windows":
        flags.append("-Ctarget-feature=+crt-static")
    command = ["cargo", "build", "--release", "--locked", "--target", platform.rust_target]
    for program in RUST_PROGRAMS:
        command += ["-p", program]
    environment = {"ORNIS_SIGSTORE_SHA256": sigstore_sha256, "CARGO_ENCODED_RUSTFLAGS": FLAG_SEPARATOR.join(flags)}
    if platform.is_linux:
        environment["CC_" + platform.rust_target.replace("-", "_")] = "musl-gcc"
    if platform.is_macos:
        environment["MACOSX_DEPLOYMENT_TARGET"] = platforms.MACOS_MINIMUM
    return command, environment


def build(platform, output, run=subprocess.run):
    """Builds every program of the platform into the output directory."""
    output = pathlib.Path(output)
    output.mkdir(parents=True, exist_ok=True)
    toolchain = go_toolchain((ROOT / SIGSTORE_DIRECTORY / "go.mod").read_text(encoding="utf-8"))
    command, environment = sigstore_build(platform, output, toolchain)
    run(command, cwd=ROOT / SIGSTORE_DIRECTORY, env={**os.environ, **environment}, check=True)
    sigstore_sha256 = sha256_of(output / ("ornis-sigstore" + platform.program_suffix))
    cargo_home = os.environ.get("CARGO_HOME", str(pathlib.Path.home() / ".cargo"))
    command, environment = delivery_build(platform, sigstore_sha256, ROOT, cargo_home)
    run(command, cwd=ROOT, env={**os.environ, **environment}, check=True)
    for program in RUST_PROGRAMS:
        name = program + platform.program_suffix
        shutil.copyfile(ROOT / "target" / platform.rust_target / "release" / name, output / name)
        if not platform.program_suffix:
            (output / name).chmod(0o755)


def main(arguments):
    """Builds the programs of the platform named by the arguments."""
    if len(arguments) != 2:
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    build(platforms.platform(arguments[0]), arguments[1])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
