"""What `fetch.py` does with a file that is not the pinned one (FLU-5.9)."""

import hashlib
import io
import json
import pathlib
import sys
import tarfile
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import fetch  # noqa: E402  (the directory of the script is added just above)


def archive_with(*names):
    """A tar file that has a file for each of `names`."""
    body = io.BytesIO()
    with tarfile.open(fileobj=body, mode="w:gz") as files:
        for name in names:
            member = tarfile.TarInfo(name)
            member.size = len(name)
            files.addfile(member, io.BytesIO(name.encode()))
    return body.getvalue()


def pin_of(body):
    """The pin of an invented program."""
    digest = hashlib.sha256(body).hexdigest()
    return {"name": "pebble", "version": "1", "address": "https://example.com/p.tar.gz", "sha256": digest}


class Fetch(unittest.TestCase):
    def test_flu_5_9_only_the_program_of_a_file_with_the_pinned_sha_256_is_written(self):
        body = archive_with("folder/pebble", "../outside", "folder/other")
        with tempfile.TemporaryDirectory() as folder:
            fetch.fetch([pin_of(body)], pathlib.Path(folder, "programs"), lambda _: body)
            self.assertEqual([path.name for path in pathlib.Path(folder).rglob("*") if path.is_file()], ["pebble"])

    def test_flu_5_9_a_file_with_another_sha_256_is_never_written(self):
        body = archive_with("folder/pebble")
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaises(fetch.Refused):
                fetch.fetch([pin_of(body)], pathlib.Path(folder), lambda _: body + b"more")
            self.assertEqual(list(pathlib.Path(folder).iterdir()), [])

    def test_tec_1_every_pin_has_a_version_an_https_address_and_a_sha_256(self):
        pins = json.loads(fetch.PINS.read_text(encoding="utf-8"))["files"]
        self.assertEqual([pin["name"] for pin in pins][:2], ["pebble", "bind9"])
        for pin in pins:
            self.assertEqual(sorted(pin), ["address", "name", "sha256", "version"])
            self.assertTrue(pin["address"].startswith("https://"))
            self.assertRegex(pin["sha256"], "^[0-9a-f]{64}$")


if __name__ == "__main__":
    unittest.main()
