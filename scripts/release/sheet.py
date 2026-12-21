"""The release sheet of `ornis` (DLV-5, DLV-14.16) and the checksums file (DLV-4.1).

The sheet lists every archive and bill of materials of the release with its SHA-256 and its
size (DLV-5.4), and holds the values DLV-14.16 gives for the release of `ornis`. The checksums
file lists the sheet and every file of the sheet, and the other attached files given, in the
output format of `sha256sum`, sorted by name in byte order.
"""

import hashlib
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import platforms  # noqa: E402  (the directory of the release scripts is added just above)

REPOSITORY = "https://github.com/eribertocz/ornis"
RELEASE_WORKFLOW = ".github/workflows/release.yml"
EXIT_CODES = (
    (0, "The release meets the declared C6 version"),
    (1, "The release has at least one finding"),
    (2, "The check could not be completed, or the arguments are invalid"),
)


def programs(version):
    """The programs of the release with their roles (DLV-14.16): `ornis-delivery`, `ornis-sigstore`,
    and in every version `0.2.y` and no other, `ornis-practical-test` (PRT-2.1)."""
    found = [("ornis-delivery", "main"), ("ornis-sigstore", "helper")]
    if version.split(".")[:2] == ["0", "2"]:
        found.append(("ornis-practical-test", "helper"))
    return found


def sha256_of(content):
    """The lower-case hexadecimal SHA-256 of bytes."""
    return hashlib.sha256(content).hexdigest()


def release_files(version):
    """`(name, role, platform)` of every archive and bill of materials, sorted by name."""
    found = []
    for platform in platforms.PLATFORMS:
        stem = f"ornis-{version}-{platform.identifier}"
        found.append((stem + platform.archive_suffix, "archive", platform.identifier))
        found.append((stem + ".cdx.json", "bill_of_materials", platform.identifier))
    return sorted(found, key=lambda entry: entry[0].encode("utf-8"))


def file_entries(directory, version):
    """The entries of `files`, read from the files in the directory."""
    entries = []
    for name, role, platform in release_files(version):
        content = (pathlib.Path(directory) / name).read_bytes()
        entries.append({"name": name, "role": role, "platform": platform, "sha256": sha256_of(content), "size": len(content)})
    return entries


def sheet(directory, version, commit):
    """The release sheet of `ornis` for the files in the directory, as a JSON-ready object."""
    return {
        "delivery_contract": "1.0",
        "module": "ornis",
        "version": version,
        "kind": "tool",
        "source": {"repository": REPOSITORY, "tag": f"v{version}", "commit": commit, "release_workflow": RELEASE_WORKFLOW},
        "platforms": [platform.identifier for platform in platforms.PLATFORMS],
        "files": file_entries(directory, version),
        "programs": [{"name": name, "role": role} for name, role in programs(version)],
        "commands": {"version": ["--version"]},
        "configuration": None,
        "exit_codes": [{"code": code, "meaning": meaning} for code, meaning in EXIT_CODES],
        "state": [],
        "backup": {"method": "none"},
        "upgrade": {"reads_state_from": ">=0.0.0", "migration": "none", "downgrade": "supported", "configuration_changes": []},
        "accepts": [],
        "provides": [],
        "resources": {"memory_mib": 256, "disk_mib": 4096},
        "identity": None,
        "advisories": f"{REPOSITORY}/security/advisories",
        "fixes_advisories": [],
    }


def sheet_name(version):
    """`ornis-<version>-release.json`."""
    return f"ornis-{version}-release.json"


def checksums_name(version):
    """`ornis-<version>-sha256sums.txt`."""
    return f"ornis-{version}-sha256sums.txt"


def write_sheet(directory, version, commit):
    """Writes the sheet into the directory: two-space indentation and one final newline."""
    text = json.dumps(sheet(directory, version, commit), indent=2, ensure_ascii=False) + "\n"
    (pathlib.Path(directory) / sheet_name(version)).write_text(text, encoding="utf-8")


def checksums_text(directory, names):
    """The lines `<sha256>  <name>` of the named files of the directory, sorted by name in byte order."""
    lines = []
    for name in sorted(set(names), key=lambda name: name.encode("utf-8")):
        lines.append(f"{sha256_of((pathlib.Path(directory) / name).read_bytes())}  {name}\n")
    return "".join(lines)


def write_checksums(directory, version, attached=()):
    """Writes the checksums file: the sheet, every file of the sheet and the attached files."""
    names = [name for name, _, _ in release_files(version)] + [sheet_name(version), *attached]
    (pathlib.Path(directory) / checksums_name(version)).write_text(checksums_text(directory, names), encoding="utf-8", newline="\n")


def signed_names(version):
    """Every file that has its signature `<file>.sigstore.json` (DLV-4.2), sorted by name."""
    names = [name for name, _, _ in release_files(version)] + [sheet_name(version), checksums_name(version)]
    return sorted(names, key=lambda name: name.encode("utf-8"))


def main(arguments):
    """`signed <version>` prints the files to sign as one JSON list, for the workflow."""
    if len(arguments) == 2 and arguments[0] == "signed":
        print(json.dumps(signed_names(arguments[1])))
        return 0
    print("usage: sheet.py signed <version>", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
