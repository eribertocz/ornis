import io
import pathlib
import tarfile
import tempfile
import unittest
import zipfile

import archive

BILL = {
    "components": [
        {"type": "application", "name": "ornis-delivery", "version": "0.1.0", "licenses": [{"expression": "Apache-2.0"}]},
        {"type": "library", "name": "serde", "version": "1.0.0", "licenses": [{"expression": "MIT OR Apache-2.0"}]},
        {"type": "library", "name": "acme", "version": "2.0.0", "licenses": [{"license": {"id": "MIT"}}]},
    ]
}


def invented_entries():
    programs = {"ornis-delivery": b"\x7fELF delivery", "ornis-sigstore": b"\x7fELF sigstore"}
    trust = {"timestamp.json": b"{}", "1.root.json": b"{}"}
    return archive.entries(programs, trust, b"Invented licence text\n", archive.notices_text(BILL))


class ArchiveTest(unittest.TestCase):
    def test_dlv_3_5_an_archive_holds_its_files_at_its_root_with_license_and_notices(self):
        names = [name for name, _, _ in invented_entries()]
        self.assertEqual(
            names,
            ["LICENSE", "NOTICES", "ornis-delivery", "ornis-sigstore", "trust/", "trust/1.root.json", "trust/timestamp.json"],
        )

    def test_dlv_3_5_notices_name_every_third_party_component_of_the_bill(self):
        self.assertEqual(archive.notices_text(BILL), "acme 2.0.0 MIT\nserde 1.0.0 MIT OR Apache-2.0\n")

    def test_dlv_3_5_the_tar_gz_has_programs_executable_and_no_owner(self):
        content = archive.tar_gz(invented_entries(), 1766000000)
        with tarfile.open(fileobj=io.BytesIO(content), mode="r:gz") as opened:
            members = {member.name: member for member in opened.getmembers()}
        self.assertEqual(members["ornis-delivery"].mode, 0o755)
        self.assertEqual(members["LICENSE"].mode, 0o644)
        self.assertTrue(members["trust"].isdir())
        self.assertEqual({(member.uid, member.gid, member.mtime) for member in members.values()}, {(0, 0, 1766000000)})

    def test_dlv_3_5_the_zip_keeps_the_names_and_the_modes(self):
        content = archive.zip_bytes(invented_entries(), 1766000000)
        with zipfile.ZipFile(io.BytesIO(content)) as opened:
            self.assertEqual(opened.namelist()[:2], ["LICENSE", "NOTICES"])
            self.assertEqual(opened.read("NOTICES"), archive.notices_text(BILL).encode())
            self.assertEqual(opened.getinfo("ornis-sigstore").external_attr >> 16, 0o100755)

    def test_cin_2_3_the_same_files_give_the_same_archive(self):
        for writer in (archive.tar_gz, archive.zip_bytes):
            self.assertEqual(writer(invented_entries(), 1766000000), writer(invented_entries(), 1766000000))

    def test_dlv_3_2_the_name_of_the_file_chooses_zip_or_tar_gz(self):
        with tempfile.TemporaryDirectory() as directory:
            archive.write_archive(pathlib.Path(directory, "ornis-0.1.0-windows-x86-64.zip"), invented_entries(), 0)
            archive.write_archive(pathlib.Path(directory, "ornis-0.1.0-linux-x86-64.tar.gz"), invented_entries(), 0)
            self.assertTrue(zipfile.is_zipfile(pathlib.Path(directory, "ornis-0.1.0-windows-x86-64.zip")))
            self.assertEqual(pathlib.Path(directory, "ornis-0.1.0-linux-x86-64.tar.gz").read_bytes()[:2], b"\x1f\x8b")


if __name__ == "__main__":
    unittest.main()
