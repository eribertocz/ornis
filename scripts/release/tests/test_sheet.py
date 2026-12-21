import json
import pathlib
import re
import tempfile
import unittest

import platforms
import sheet

COMMIT = "0123456789abcdef0123456789abcdef01234567"
ROOT = pathlib.Path(__file__).resolve().parents[3]
EXAMPLE = ROOT / "spec" / "contracts" / "examples" / "release-sheet-1" / "ornis.json"
CHECKSUM_LINE = re.compile(r"^[0-9a-f]{64}  \S+\n$")


def invented_release(directory, version="0.1.0"):
    for index, (name, _, _) in enumerate(sheet.release_files(version)):
        pathlib.Path(directory, name).write_bytes(f"invented file {index}".encode())


class SheetTest(unittest.TestCase):
    def test_dlv_14_1_every_platform_of_dlv_2_2_has_an_archive(self):
        identifiers = [platform.identifier for platform in platforms.PLATFORMS]
        self.assertEqual(identifiers, ["linux-x86-64", "linux-arm64", "macos-x86-64", "macos-arm64", "windows-x86-64"])
        archives = [name for name, role, _ in sheet.release_files("0.1.0") if role == "archive"]
        self.assertEqual(len(archives), 5)
        self.assertIn("ornis-0.1.0-windows-x86-64.zip", archives)
        self.assertIn("ornis-0.1.0-linux-arm64.tar.gz", archives)

    def test_dlv_3_2_the_files_of_the_release_have_the_names_of_c6(self):
        names = [name for name, _, _ in sheet.release_files("0.1.0")]
        self.assertEqual(names, sorted(names))
        self.assertIn("ornis-0.1.0-macos-arm64.cdx.json", names)
        self.assertEqual(sheet.sheet_name("0.1.0"), "ornis-0.1.0-release.json")
        self.assertEqual(sheet.checksums_name("0.1.0"), "ornis-0.1.0-sha256sums.txt")

    def test_dlv_14_16_the_sheet_of_ornis_has_the_values_of_the_rule(self):
        with tempfile.TemporaryDirectory() as directory:
            invented_release(directory)
            written = sheet.sheet(directory, "0.1.0", COMMIT)
        example = json.loads(EXAMPLE.read_text(encoding="utf-8"))
        for document in (written, example):
            del document["files"]
            document["source"].pop("repository")
            document.pop("advisories")
        self.assertEqual(written, example)
        self.assertEqual(list(written), list(example))

    def test_dlv_14_16_every_version_0_2_y_and_no_other_lists_ornis_practical_test_as_a_helper(self):
        helper = {"name": "ornis-practical-test", "role": "helper"}
        for version, listed in [("0.1.0", False), ("0.2.0", True), ("0.2.7", True), ("0.3.0", False), ("1.2.0", False)]:
            with tempfile.TemporaryDirectory() as directory:
                invented_release(directory, version)
                written = sheet.sheet(directory, version, COMMIT)
            self.assertEqual(helper in written["programs"], listed, version)
            self.assertEqual(written["programs"][:2], [{"name": "ornis-delivery", "role": "main"}, {"name": "ornis-sigstore", "role": "helper"}])

    def test_dlv_14_16_the_source_is_the_repository_and_the_release_workflow_of_ornis(self):
        with tempfile.TemporaryDirectory() as directory:
            invented_release(directory)
            written = sheet.sheet(directory, "0.1.0", COMMIT)
        self.assertEqual(
            written["source"],
            {"repository": "https://github.com/eribertocz/ornis", "tag": "v0.1.0", "commit": COMMIT, "release_workflow": ".github/workflows/release.yml"},
        )
        self.assertEqual(written["advisories"], "https://github.com/eribertocz/ornis/security/advisories")

    def test_dlv_5_4_every_archive_and_bill_is_listed_with_its_sha256_and_size(self):
        with tempfile.TemporaryDirectory() as directory:
            invented_release(directory)
            files = sheet.sheet(directory, "0.1.0", COMMIT)["files"]
        self.assertEqual([entry["name"] for entry in files], [name for name, _, _ in sheet.release_files("0.1.0")])
        first = files[0]
        self.assertEqual(first["role"], "bill_of_materials")
        self.assertEqual(first["platform"], "linux-arm64")
        self.assertEqual(first["size"], len(b"invented file 0"))
        self.assertEqual(first["sha256"], sheet.sha256_of(b"invented file 0"))

    def test_dlv_4_1_the_checksums_list_the_sheet_and_the_files_sorted_in_the_format_of_sha256sum(self):
        with tempfile.TemporaryDirectory() as directory:
            invented_release(directory)
            pathlib.Path(directory, "1.root.json").write_bytes(b"{}")
            sheet.write_sheet(directory, "0.1.0", COMMIT)
            sheet.write_checksums(directory, "0.1.0", ["1.root.json"])
            text = pathlib.Path(directory, "ornis-0.1.0-sha256sums.txt").read_bytes().decode("utf-8")
        lines = text.splitlines(keepends=True)
        names = [line.split("  ")[1].rstrip("\n") for line in lines]
        self.assertEqual(names, sorted(names, key=lambda name: name.encode("utf-8")))
        self.assertTrue(all(CHECKSUM_LINE.match(line) for line in lines))
        self.assertIn("ornis-0.1.0-release.json", names)
        self.assertIn("1.root.json", names)
        self.assertNotIn("ornis-0.1.0-sha256sums.txt", names)
        self.assertNotIn("\r", text)

    def test_dlv_4_2_every_file_of_c6_is_signed_and_nothing_else(self):
        names = sheet.signed_names("0.1.0")
        self.assertEqual(len(names), 12)
        self.assertIn("ornis-0.1.0-sha256sums.txt", names)
        self.assertIn("ornis-0.1.0-release.json", names)
        self.assertFalse(any(name.endswith(".schema.json") for name in names))


if __name__ == "__main__":
    unittest.main()
