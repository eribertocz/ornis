"""The delivery check of every published release of the modules (CIN-3.1, DLV-14.9).

The modules are the five of CMP-6 without `ornis`. A release is every published release that is
not a draft, pre-releases included. A release is already checked when an issue titled
`Delivery check: <module> <version>` exists, open or closed; otherwise `ornis-delivery check
--release` runs on it and one issue labelled `cross-module` is opened with its exit code, the
lines of its standard output in a code block, and its report in a `json` code block.
"""

import pathlib
import subprocess
import tempfile

OWNER = "eribertocz"
REPOSITORY = "ornis"
MODULES = ("mergus", "menura", "accipiter", "ceyx", "nucifraga")
LABEL = "cross-module"


def title(module, version):
    """`Delivery check: <module> <version>`."""
    return f"Delivery check: {module} {version}"


def published_versions(client, module):
    """The version of every published release of a module that is not a draft, oldest first."""
    releases = client.pages(f"/repos/{OWNER}/{module}/releases")
    return [release["tag_name"].removeprefix("v") for release in reversed(releases) if not release["draft"]]


def existing_titles(client):
    """The title of every issue of this repository, open or closed; pull requests left out."""
    issues = client.pages(f"/repos/{OWNER}/{REPOSITORY}/issues?state=all")
    return {issue["title"] for issue in issues if "pull_request" not in issue}


def run_check(program, module, version):
    """`(exit code, standard output, report)` of `ornis-delivery check --release`.

    The report is empty when the check wrote none, as for arguments it refuses (DLV-14.13).
    """
    with tempfile.TemporaryDirectory() as directory:
        report = pathlib.Path(directory) / "report.json"
        command = [str(program), "check", "--release", module, version, "--report", str(report)]
        completed = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", check=False)
        text = report.read_text(encoding="utf-8") if report.is_file() else ""
    return completed.returncode, completed.stdout, text


def body(exit_code, output, report):
    """The description of the issue of one checked release."""
    output = output if output.endswith("\n") or not output else output + "\n"
    report = report if report.endswith("\n") or not report else report + "\n"
    return f"Exit code: {exit_code}\n\n```\n{output}```\n\n```json\n{report}```\n"


def check_new_releases(client, check):
    """Checks every release not checked yet and opens its issue; returns the titles opened.

    `check(module, version)` gives `(exit code, standard output, report)`.
    """
    known = existing_titles(client)
    opened = []
    for module in MODULES:
        for version in published_versions(client, module):
            name = title(module, version)
            if name in known:
                continue
            exit_code, output, report = check(module, version)
            client.request("POST", f"/repos/{OWNER}/{REPOSITORY}/issues", {"title": name, "body": body(exit_code, output, report), "labels": [LABEL]})
            known.add(name)
            opened.append(name)
    return opened
