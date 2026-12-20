"""The verdict of the delivery check in the dry run of the release workflow.

Usage: `python3 -I scripts/release/dry_run.py <report>`.

The dry run, on a pull request, builds and assembles the whole release but signs nothing, so the
check of its own files reports one `ORN_DLV_SIGNATURE_MISSING` for every file that must be
signed (DLV-4.2). Any other finding fails the dry run, as it would fail the release (CIN-2.3).
"""

import json
import pathlib
import sys

EXPECTED = "ORN_DLV_SIGNATURE_MISSING"


def unexpected_findings(report):
    """The findings of a report other than a missing signature."""
    return [finding for finding in report["findings"] if finding["code"] != EXPECTED]


def main(arguments):
    """Prints every unexpected finding of the report and fails when there is one."""
    if len(arguments) != 1:
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    report = json.loads(pathlib.Path(arguments[0]).read_text(encoding="utf-8"))
    found = unexpected_findings(report)
    for finding in found:
        print(json.dumps(finding, ensure_ascii=False))
    return 1 if found or not report["findings"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
