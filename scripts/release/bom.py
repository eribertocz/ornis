"""The bill of materials of one archive of a release of `ornis` (DLV-4.5), in CycloneDX 1.5.

It describes the programs of the archive, `ornis-delivery`, `ornis-sigstore` and, in 0.2.y,
`ornis-practical-test` (`sheet.programs`), and every component compiled into them, each with its
name, its version and its licence as an SPDX expression, and its package URL when it has one:

- the crates of the Rust programs, from `cargo cyclonedx` for the target of the platform, each
  crate once (`merge_bills`); the crates of the workspace carry the licence of the repository
  (`licence.py`);
- the Go modules of `ornis-sigstore`, from the build information of the program
  (`go version -m`), with the licences `go-licenses report` finds; the module of this
  repository carries the licence of the repository;
- the standard libraries of Rust and Go, which both programs embed.

The document holds no time, no serial number and no path of the machine, so the same programs
give the same bill.
"""

import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import sheet  # noqa: E402  (the directory of the release scripts is added just above)

SPEC_VERSION = "1.5"
WORKSPACE_PURL = "download_url=file://"
UNKNOWN = "Unknown"
# The licence file of these modules is the short Apache-2.0 notice, which go-licenses cannot
# classify; each was read and is Apache-2.0, as the `go-licenses` check of the justfile says.
READ_BY_HAND = {
    "github.com/cyberphone/json-canonicalization": "Apache-2.0",
    "github.com/in-toto/attestation": "Apache-2.0",
    "github.com/in-toto/in-toto-golang": "Apache-2.0",
}
RUST_STANDARD_LIBRARY_LICENCE = "MIT OR Apache-2.0"
GO_STANDARD_LIBRARY_LICENCE = "BSD-3-Clause"


class LicenceUnknown(Exception):
    """A component of a program has no licence the tools can name."""


def expression(licence):
    """The licence list of CycloneDX for one SPDX expression."""
    return [{"expression": licence}]


def component(name, version, licences, purl=None, kind="library"):
    """One component, its members in a fixed order."""
    entry = {"type": kind, "name": name, "version": version, "licenses": licences}
    if purl:
        entry["purl"] = purl
    return entry


def merge_bills(cargo_bills):
    """One `cargo cyclonedx` document of the crates of several programs, each crate once, in the
    order of its first appearance."""
    found, seen = [], set()
    for cargo_bill in cargo_bills:
        for crate in cargo_bill.get("components", []):
            key = (crate.get("name"), crate.get("version"), crate.get("purl"))
            if key not in seen:
                seen.add(key)
                found.append(crate)
    return {"components": found}


def rust_components(cargo_bill, licence):
    """The crates of a `cargo cyclonedx` document; the crates of the workspace get the licence."""
    found = []
    for crate in cargo_bill.get("components", []):
        purl = crate.get("purl", "")
        if WORKSPACE_PURL in purl:
            found.append(component(crate["name"], crate["version"], expression(licence)))
        elif crate.get("licenses"):
            found.append(component(crate["name"], crate["version"], crate["licenses"], purl))
        else:
            raise LicenceUnknown(crate["name"])
    return found


def go_modules(build_information):
    """The toolchain and the `(module, version)` of every dependency of `go version -m`.

    The first line is `<program>: <toolchain>`; a dependency is a `dep` line, replaced by the
    `=>` line that follows it, if any.
    """
    lines = build_information.splitlines()
    if not lines or ": go" not in lines[0]:
        raise ValueError("the build information names no Go toolchain")
    toolchain = lines[0].rsplit(": ", 1)[1].strip()
    modules = []
    for line in lines[1:]:
        fields = line.strip().split("\t")
        if len(fields) >= 3 and fields[0] == "dep":
            modules.append((fields[1], fields[2]))
        elif len(fields) >= 3 and fields[0] == "=>" and modules:
            modules[-1] = (fields[1], fields[2])
    return toolchain, modules


def go_report_licences(report):
    """`{package path: {licence, ...}}` of the CSV lines `<path>,<address>,<licence>` of
    `go-licenses report`."""
    licences = {}
    for line in report.splitlines():
        if line.count(",") >= 2:
            path, _, name = line.rsplit(",", 2)
            licences.setdefault(path.strip(), set()).add(name.strip())
    return licences


def module_licence(module, report_licences):
    """The SPDX expression of a Go module: every licence of its packages, joined with `AND`."""
    if module in READ_BY_HAND:
        return READ_BY_HAND[module]
    names = set()
    for path, found in report_licences.items():
        if path == module or path.startswith(module + "/"):
            names |= found
    names.discard(UNKNOWN)
    if not names:
        raise LicenceUnknown(module)
    return " AND ".join(sorted(names))


def go_components(build_information, report):
    """The Go modules of `ornis-sigstore` and the Go standard library."""
    toolchain, modules = go_modules(build_information)
    report_licences = go_report_licences(report)
    found = [component("stdlib", toolchain.removeprefix("go"), expression(GO_STANDARD_LIBRARY_LICENCE))]
    for module, version in modules:
        found.append(component(module, version, expression(module_licence(module, report_licences)), f"pkg:golang/{module}@{version}"))
    return found


def bill(version, rust_version, cargo_bill, build_information, report, licence):
    """The bill of materials of one archive, as a JSON-ready object."""
    programs = [component(name, version, expression(licence), kind="application") for name, _ in sheet.programs(version)]
    rust = [component("std", rust_version, expression(RUST_STANDARD_LIBRARY_LICENCE))]
    components = programs + rust + rust_components(cargo_bill, licence) + go_components(build_information, report)
    return {
        "bomFormat": "CycloneDX",
        "specVersion": SPEC_VERSION,
        "version": 1,
        "metadata": {"component": {"type": "application", "name": "ornis", "version": version}},
        "components": components,
    }


def bill_text(document):
    """The bill as UTF-8 text: two-space indentation and one final newline."""
    return json.dumps(document, indent=2, ensure_ascii=False) + "\n"
