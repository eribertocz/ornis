"""Download the programs of `programs.json` into a folder, for the tests of the check `acme`.

Every file is compared with its SHA-256 before anything opens it. One that differs is deleted, never opened, and the
command fails: a pin is corrected only by a person who read what the publisher states (FLU-5.9). Nothing is installed:
the packages are opened beside each other in the folder, and only the tests start what is in them.

    python3 -I tests/acme/fetch.py <folder>
"""

import hashlib
import json
import pathlib
import subprocess
import sys
import tarfile
import urllib.request

PINS = pathlib.Path(__file__).resolve().parent / "programs.json"
# The longest that one connection may be silent, and the most bytes of one file.
SECONDS = 60
MOST_BYTES = 64 * 1024 * 1024
NEEDED = ("pebble", "usr/sbin/named")


class Refused(Exception):
    """A file that is not the one that its publisher states."""


def download(address):
    """The bytes at `address`."""
    with urllib.request.urlopen(address, timeout=SECONDS) as answer:
        body = answer.read(MOST_BYTES + 1)
    if len(body) > MOST_BYTES:
        raise Refused(f"{address}: more than {MOST_BYTES} bytes")
    return body


def checked(pin, body):
    """`body`, when it is the file of `pin`."""
    found = hashlib.sha256(body).hexdigest()
    if found != pin["sha256"]:
        raise Refused(f"{pin['name']} {pin['version']}: its SHA-256 is {found}, and the pin says {pin['sha256']}")
    return body


def open_program(archive, name, folder):
    """Take the one file called `name` out of the tar file `archive`: nothing else of it is written."""
    with tarfile.open(archive) as files:
        found = [member for member in files if member.isfile() and pathlib.PurePosixPath(member.name).name == name]
        if len(found) != 1:
            raise Refused(f"{archive.name} has {len(found)} files called {name}")
        target = folder / name
        target.write_bytes(files.extractfile(found[0]).read())
        target.chmod(0o755)


def open_package(archive, folder):
    """Open the package `archive` in `folder`, without installing it."""
    subprocess.run(["dpkg-deb", "--extract", str(archive), str(folder)], check=True, timeout=SECONDS)


def fetch(pins, folder, load=download):
    """Have every program of `pins` in `folder`."""
    folder.mkdir(parents=True, exist_ok=True)
    for pin in pins:
        body = checked(pin, load(pin["address"]))
        archive = folder / pathlib.PurePosixPath(pin["address"]).name
        archive.write_bytes(body)
        if archive.suffix == ".deb":
            open_package(archive, folder)
        else:
            open_program(archive, pin["name"], folder)
        archive.unlink()
        print(f"ok {pin['name']} {pin['version']}")


def main(arguments):
    """Fetch them into the folder that the arguments give."""
    if len(arguments) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    folder = pathlib.Path(arguments[0])
    try:
        fetch(json.loads(PINS.read_text(encoding="utf-8"))["files"], folder)
    except (Refused, OSError, subprocess.SubprocessError) as error:
        print(f"failed acme-programs: {error}", file=sys.stderr)
        return 1
    missing = [name for name in NEEDED if not (folder / name).is_file()]
    if missing:
        print(f"failed acme-programs: {', '.join(missing)} missing", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
