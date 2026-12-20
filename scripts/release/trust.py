"""Writes the Sigstore trust material current at the build of a release (DLV-14.10, TEC-5.4).

Usage: `python3 -I scripts/release/trust.py <directory>`.

The files come from the TUF repository of the public Sigstore instance and are written in the
form `ornis-sigstore` reads: `<version>.root.json` for every root, then `timestamp.json`,
`snapshot.json`, `targets.json` and `trusted_root.json`. Nothing here trusts them: the
programs verify them against the TUF root they embed, without network, and the release check
fails when they do not verify (CIN-2.3).
"""

import json
import pathlib
import sys
import urllib.error
import urllib.request

REPOSITORY = "https://tuf-repo-cdn.sigstore.dev"
TRUSTED_ROOT = "trusted_root.json"
ABSENT_STATUSES = (403, 404)
MAXIMUM_ROOTS = 1000


def fetch(url):
    """The bytes at a URL of the TUF repository, or `None` when the file does not exist."""
    try:
        with urllib.request.urlopen(url, timeout=60) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        if error.code in ABSENT_STATUSES:
            return None
        raise


def required(fetch, url):
    """The bytes at a URL that must exist."""
    content = fetch(url)
    if content is None:
        raise FileNotFoundError(url)
    return content


def roots(fetch):
    """Every root of the repository, in version order: `{"1.root.json": bytes, ...}`."""
    found = {}
    for version in range(1, MAXIMUM_ROOTS):
        content = fetch(f"{REPOSITORY}/{version}.root.json")
        if content is None:
            return found
        found[f"{version}.root.json"] = content
    raise ValueError("the TUF repository has more roots than expected")


def top_level(fetch):
    """The timestamp, the snapshot and the targets current now, and the trusted root they name."""
    timestamp = required(fetch, f"{REPOSITORY}/timestamp.json")
    snapshot_version = json.loads(timestamp)["signed"]["meta"]["snapshot.json"]["version"]
    snapshot = required(fetch, f"{REPOSITORY}/{snapshot_version}.snapshot.json")
    targets_version = json.loads(snapshot)["signed"]["meta"]["targets.json"]["version"]
    targets = required(fetch, f"{REPOSITORY}/{targets_version}.targets.json")
    digest = json.loads(targets)["signed"]["targets"][TRUSTED_ROOT]["hashes"]["sha256"]
    trusted_root = required(fetch, f"{REPOSITORY}/targets/{digest}.{TRUSTED_ROOT}")
    return {
        "timestamp.json": timestamp,
        "snapshot.json": snapshot,
        "targets.json": targets,
        TRUSTED_ROOT: trusted_root,
    }


def write_trust(directory, fetch=fetch):
    """Writes the trust material into the directory and returns the names written, sorted."""
    directory = pathlib.Path(directory)
    directory.mkdir(parents=True, exist_ok=True)
    files = {**roots(fetch), **top_level(fetch)}
    for name, content in files.items():
        (directory / name).write_bytes(content)
    return sorted(files)


def main(arguments):
    """Writes the trust material into the directory named by the arguments."""
    if len(arguments) != 1:
        print(__doc__.strip().splitlines()[2], file=sys.stderr)
        return 2
    write_trust(arguments[0])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
