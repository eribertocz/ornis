"""The archives of a release of `ornis` (DLV-3.2, DLV-3.5), written the same way every time.

An archive holds its files at its root: the two programs, the directory `trust/` of the
Sigstore trust material (TEC-5.4), `LICENSE` and `NOTICES`. Entries are sorted by name; every
entry has the time of the commit built, owner and group 0, and the mode 0755 for a program or a
directory and 0644 for any other file, so the same files give the same archive.
"""

import gzip
import io
import pathlib
import tarfile
import time
import zipfile

PROGRAM_MODE = 0o755
FILE_MODE = 0o644
DIRECTORY_MODE = 0o755
ZIP_EARLIEST = 315532800  # 1980-01-01, the earliest time a zip entry can hold
REGULAR_FILE = 0o100000
DIRECTORY = 0o040000


def notices_text(document):
    """`NOTICES`: one line `<name> <version> <licence>` per third-party component of the bill,
    sorted, from the bill of materials of the archive (DLV-4.5)."""
    lines = set()
    for entry in document["components"]:
        if entry["type"] == "application":
            continue
        licences = " AND ".join(
            choice.get("expression") or choice["license"].get("id", "") for choice in entry["licenses"]
        )
        lines.add(f"{entry['name']} {entry['version']} {licences}")
    return "".join(line + "\n" for line in sorted(lines))


def entries(programs, trust, licence_text, notices):
    """Every entry of an archive as `(name, bytes or None for a directory, mode)`, sorted.

    `programs` maps a program name to its bytes; `trust` maps a file name of the trust
    material to its bytes.
    """
    found = [(name, content, PROGRAM_MODE) for name, content in programs.items()]
    found.append(("LICENSE", licence_text, FILE_MODE))
    found.append(("NOTICES", notices.encode("utf-8"), FILE_MODE))
    found.append(("trust/", None, DIRECTORY_MODE))
    found.extend((f"trust/{name}", content, FILE_MODE) for name, content in trust.items())
    return sorted(found, key=lambda entry: entry[0].encode("utf-8"))


def tar_gz(entries, commit_time):
    """The bytes of a gzip-compressed tar of the entries."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as archive:
        for name, content, mode in entries:
            information = tarfile.TarInfo(name.rstrip("/"))
            information.mtime, information.mode, information.uid, information.gid = commit_time, mode, 0, 0
            information.uname = information.gname = ""
            if content is None:
                information.type = tarfile.DIRTYPE
                archive.addfile(information)
            else:
                information.size = len(content)
                archive.addfile(information, io.BytesIO(content))
    compressed = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=compressed, mtime=0, compresslevel=9) as stream:
        stream.write(raw.getvalue())
    return compressed.getvalue()


def zip_bytes(entries, commit_time):
    """The bytes of a zip of the entries, deflated."""
    stamp = time.gmtime(max(commit_time, ZIP_EARLIEST))[:6]
    raw = io.BytesIO()
    with zipfile.ZipFile(raw, mode="w") as archive:
        for name, content, mode in entries:
            information = zipfile.ZipInfo(name, date_time=stamp)
            information.create_system = 3
            kind = DIRECTORY if content is None else REGULAR_FILE
            information.external_attr = (kind | mode) << 16
            information.compress_type = zipfile.ZIP_STORED if content is None else zipfile.ZIP_DEFLATED
            archive.writestr(information, b"" if content is None else content)
    return raw.getvalue()


def write_archive(path, entries, commit_time):
    """Writes the archive at `path`, a `.zip` or a `.tar.gz` by its name."""
    path = pathlib.Path(path)
    content = zip_bytes(entries, commit_time) if path.name.endswith(".zip") else tar_gz(entries, commit_time)
    path.write_bytes(content)
