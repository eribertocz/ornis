import json
import pathlib
import tempfile
import unittest

import dry_run
import trust

DIGEST = "f" * 64


def invented_repository():
    files = {
        f"{trust.REPOSITORY}/1.root.json": b'{"root": 1}',
        f"{trust.REPOSITORY}/2.root.json": b'{"root": 2}',
        f"{trust.REPOSITORY}/timestamp.json": json.dumps({"signed": {"meta": {"snapshot.json": {"version": 41}}}}).encode(),
        f"{trust.REPOSITORY}/41.snapshot.json": json.dumps({"signed": {"meta": {"targets.json": {"version": 17}}}}).encode(),
        f"{trust.REPOSITORY}/17.targets.json": json.dumps({"signed": {"targets": {"trusted_root.json": {"hashes": {"sha256": DIGEST}}}}}).encode(),
        f"{trust.REPOSITORY}/targets/{DIGEST}.trusted_root.json": b'{"trusted": "root"}',
    }
    return files.get


class TrustTest(unittest.TestCase):
    def test_dlv_14_10_the_trust_material_of_the_build_is_written_as_ornis_sigstore_reads_it(self):
        with tempfile.TemporaryDirectory() as directory:
            names = trust.write_trust(directory, invented_repository())
            self.assertEqual(names, ["1.root.json", "2.root.json", "snapshot.json", "targets.json", "timestamp.json", "trusted_root.json"])
            self.assertEqual(pathlib.Path(directory, "trusted_root.json").read_bytes(), b'{"trusted": "root"}')
            self.assertEqual(pathlib.Path(directory, "2.root.json").read_bytes(), b'{"root": 2}')

    def test_dlv_14_10_a_missing_top_level_file_stops_the_release(self):
        files = invented_repository()
        with tempfile.TemporaryDirectory() as directory, self.assertRaises(FileNotFoundError):
            trust.write_trust(directory, lambda url: None if url.endswith("17.targets.json") else files(url))


class DryRunTest(unittest.TestCase):
    def test_cin_2_3_the_dry_run_accepts_only_the_signatures_it_did_not_make(self):
        missing = {"code": "ORN_DLV_SIGNATURE_MISSING", "rule": "DLV-4.2", "file": "ornis-0.1.0-release.json"}
        layout = {"code": "ORN_DLV_ARCHIVE_LAYOUT", "rule": "DLV-3.5", "file": "ornis-0.1.0-linux-x86-64.tar.gz"}
        self.assertEqual(dry_run.unexpected_findings({"findings": [missing]}), [])
        self.assertEqual(dry_run.unexpected_findings({"findings": [missing, layout]}), [layout])

    def test_cin_2_3_the_dry_run_fails_on_any_other_finding_or_none(self):
        with tempfile.TemporaryDirectory() as directory:
            report = pathlib.Path(directory, "report.json")
            report.write_text(json.dumps({"findings": [{"code": "ORN_DLV_SIGNATURE_MISSING"}]}), encoding="utf-8")
            self.assertEqual(dry_run.main([str(report)]), 0)
            report.write_text(json.dumps({"findings": []}), encoding="utf-8")
            self.assertEqual(dry_run.main([str(report)]), 1)


if __name__ == "__main__":
    unittest.main()
