"""The files that the modules published, for the checks of the compatibility table (CMP-2.5, CMP-5.2).

Usage: `python3 -I scripts/watch/published.py <table> <directory>` leaves in `<directory>` the release sheet of each
module of each row that is not withdrawn, under its own name, for the example `check` of `ornis-compatibility`. A sheet
that nobody published is not left there, and that check says so.
"""

import hashlib
import json
import pathlib
import re
import sys
import urllib.error
import urllib.request

OWNER = "eribertocz"
MODULES = ("mergus", "menura", "accipiter", "ceyx", "nucifraga")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.+-]+)?")
FILE_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._+-]*")
LIMIT = 64 * 1024 * 1024
WITHDRAWN = "withdrawn"


class Unexpected(Exception):
    """What was published is not what the table or the sheet names."""


def sheet_name(module, version):
    """The name of the release sheet (DLV-3.2)."""
    return f"{module}-{version}-release.json"


def releases_of(table):
    """The `(module, version, digest of its sheet or None)` of every row that is not withdrawn, each once."""
    found = {}
    for row in table["rows"]:
        if row["status"] != WITHDRAWN:
            for module, version in sorted(row["modules"].items()):
                if module not in MODULES or not VERSION.fullmatch(version):
                    raise Unexpected("a module or a version of the table")
                found[(module, version, row.get("sheets", {}).get(module))] = None
    return list(found)


def download(module, version, name, opener=urllib.request.urlopen):
    """The bytes of one file of a release, or `None` when the release does not have it."""
    if not FILE_NAME.fullmatch(name):
        raise Unexpected("the name of a file")
    address = f"https://github.com/{OWNER}/{module}/releases/download/v{version}/{name}"
    try:
        with opener(urllib.request.Request(address), timeout=60) as answer:
            content = answer.read(LIMIT + 1)
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise
    if len(content) > LIMIT:
        raise Unexpected(f"{name} is too large")
    return content


def is_digest(content, digest):
    """Whether `digest` is the SHA-256 of `content`."""
    return hashlib.sha256(content).hexdigest() == digest


def bills(module, version, digest, get=download):
    """The bills of materials of a release (DLV-4.5): its sheet is the one of the row, and names the SHA-256 of each."""
    name = sheet_name(module, version)
    content = get(module, version, name)
    if content is None or (digest is not None and not is_digest(content, digest)):
        raise Unexpected(f"{name} is not the sheet of the row")
    found = []
    for file in json.loads(content)["files"]:
        if file["role"] == "bill_of_materials":
            bill = get(module, version, file["name"])
            if bill is None or not is_digest(bill, file["sha256"]):
                raise Unexpected(f"{file['name']} is not the one of its sheet")
            found.append(json.loads(bill))
    if not found:
        raise Unexpected(f"{name} names no bill of materials")
    return found


def main(arguments, get=download):
    """Leave the sheets in the directory of the arguments."""
    if len(arguments) != 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    table = json.loads(pathlib.Path(arguments[0]).read_text(encoding="utf-8"))
    for module, version, _ in releases_of(table):
        name = sheet_name(module, version)
        content = get(module, version, name)
        if content is not None:
            pathlib.Path(arguments[1], name).write_bytes(content)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
