"""Assembles the files of a release of `ornis` from the programs built for every platform (CIN-2.3).

Usage: `python3 -I scripts/release/assemble.py <version> <commit> <builds> <trust> <output>`.

`<builds>/<platform>/` holds the programs `build.py` wrote for each platform, and `<trust>`
the trust material `trust.py` wrote. Into `<output>` it writes, for every platform, the bill of
materials and the archive; then the files of the compatibility table (CMP-7.1), the contract
schemas, the trust material, the release sheet and the checksums file. It signs nothing: the
release workflow signs every file afterwards (DLV-4.2).
"""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import archive  # noqa: E402  (the directory of the release scripts is added just above)
import bom  # noqa: E402
import build  # noqa: E402
import licence  # noqa: E402
import platforms  # noqa: E402
import sheet  # noqa: E402

ROOT = build.ROOT
GO_LICENSES = "github.com/google/go-licenses/v2@v2.0.1"
SCHEMAS = ROOT / "spec" / "contracts" / "schemas"
TABLE = ROOT / "compatibility" / "table.json"


def output_of(command, cwd=ROOT, environment=None):
    """The standard output of a command that must succeed."""
    completed = subprocess.run(command, cwd=cwd, env={**os.environ, **(environment or {})}, check=True, capture_output=True, text=True)
    return completed.stdout


def rust_version():
    """The version of the pinned Rust toolchain: `1.100.1` of `rustc 1.100.1 (… …)`."""
    return output_of(["rustc", "--version"]).split()[1]


def cargo_bill(platform, program="ornis-delivery"):
    """The `cargo cyclonedx` document of the Rust program for the target of the platform.

    `cargo cyclonedx` writes one document beside the manifest of every crate of the workspace;
    only the one of the program is read, and every one is removed.
    """
    name = f"release-{platform.identifier}"
    manifest = ROOT / "crates" / program / "Cargo.toml"
    output_of([
        "cargo", "cyclonedx", "-q", "--manifest-path", str(manifest), "--format", "json", "--spec-version", "1.5",
        "--target", platform.rust_target, "--no-build-deps", "--override-filename", name,
    ])
    written = sorted((ROOT / "crates").glob(f"*/{name}.json"))
    try:
        return json.loads((manifest.parent / f"{name}.json").read_text(encoding="utf-8"))
    finally:
        for path in written:
            path.unlink()


def go_inputs(platform, program):
    """The build information of the `ornis-sigstore` built and the licences of its packages.

    The program is resolved before `go` runs in the directory of `ornis-sigstore`, so that a path
    given relative to the working directory still names it. `go-licenses` is built for the machine
    that runs it, then reads the packages for the platform with the `GOROOT` of the pinned
    toolchain: built for the platform, it could not run, and without that `GOROOT` it cannot read
    the standard library.
    """
    directory = ROOT / build.SIGSTORE_DIRECTORY
    toolchain = build.go_toolchain((directory / "go.mod").read_text(encoding="utf-8"))
    information = output_of(["go", "version", "-m", str(pathlib.Path(program).resolve())], cwd=directory, environment={"GOTOOLCHAIN": toolchain})
    go_root, executable_suffix = output_of(["go", "env", "GOROOT", "GOEXE"], cwd=directory, environment={"GOTOOLCHAIN": toolchain}).splitlines()
    with tempfile.TemporaryDirectory() as tools:
        output_of(["go", "install", GO_LICENSES], cwd=directory, environment={"GOTOOLCHAIN": toolchain, "GOBIN": tools})
        environment = {
            "GOTOOLCHAIN": toolchain, "GOROOT": go_root,
            "GOOS": platform.go_system, "GOARCH": platform.go_architecture, "CGO_ENABLED": "0",
        }
        report = output_of([str(pathlib.Path(tools) / f"go-licenses{executable_suffix}"), "report", "."], cwd=directory, environment=environment)
    return information, report


def trust_files(trust):
    """`{name: bytes}` of the trust material."""
    return {path.name: path.read_bytes() for path in sorted(pathlib.Path(trust).iterdir()) if path.is_file()}


def assemble_platform(platform, version, commit_time, builds, trust, output, repository_licence, rust):
    """Writes the bill of materials and the archive of one platform."""
    programs_directory = pathlib.Path(builds) / platform.identifier
    names = [program + platform.program_suffix for program, _ in sheet.programs(version)]
    information, report = go_inputs(platform, programs_directory / ("ornis-sigstore" + platform.program_suffix))
    rust_programs = [program for program, _ in sheet.programs(version) if program in build.RUST_PROGRAMS]
    crates = bom.merge_bills([cargo_bill(platform, program) for program in rust_programs])
    document = bom.bill(version, rust, crates, information, report, repository_licence.expression)
    stem = f"ornis-{version}-{platform.identifier}"
    (output / f"{stem}.cdx.json").write_text(bom.bill_text(document), encoding="utf-8", newline="\n")
    programs = {name: (programs_directory / name).read_bytes() for name in names}
    found = archive.entries(programs, trust_files(trust), repository_licence.text_path.read_bytes(), archive.notices_text(document))
    archive.write_archive(output / (stem + platform.archive_suffix), found, commit_time)


def attach_others(version, trust, output):
    """Writes the attached files of DLV-3.4 and returns their names."""
    output_of(["cargo", "run", "-q", "--locked", "-p", "ornis-compatibility", "--example", "publish", "--", str(TABLE), version, str(output)])
    names = [f"ornis-{version}-compatibility.json", f"ornis-{version}-compatibility.md"]
    for schema in sorted(SCHEMAS.glob("*.json")):
        shutil.copyfile(schema, output / schema.name)
        names.append(schema.name)
    for name, content in trust_files(trust).items():
        (output / name).write_bytes(content)
        names.append(name)
    return names


def assemble(version, commit, builds, trust, output):
    """Writes every file of the release into the output directory."""
    repository_licence = licence.licence()
    output = pathlib.Path(output)
    output.mkdir(parents=True, exist_ok=True)
    commit_time = int(output_of(["git", "show", "-s", "--format=%ct", commit]).strip())
    rust = rust_version()
    for platform in platforms.PLATFORMS:
        assemble_platform(platform, version, commit_time, builds, trust, output, repository_licence, rust)
    attached = attach_others(version, trust, output)
    sheet.write_sheet(output, version, commit)
    sheet.write_checksums(output, version, attached)


def main(arguments):
    """Assembles the release named by the arguments."""
    if len(arguments) != 5:
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    try:
        assemble(*arguments)
    except licence.LicenceMissing as missing:
        print(f"no licence: {missing}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
