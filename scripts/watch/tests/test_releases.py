import pathlib
import sys
import tempfile
import unittest

import releases
from tests.support import StubClient

ISSUES = "/repos/eribertocz/ornis/issues?state=all"


def answers(existing):
    found = {ISSUES: [{"title": title} for title in existing] + [{"title": "Delivery check: ceyx 0.3.0", "pull_request": {}}]}
    for module in releases.MODULES:
        found[f"/repos/eribertocz/{module}/releases"] = []
    found["/repos/eribertocz/ceyx/releases"] = [
        {"tag_name": "v0.3.0", "draft": False, "prerelease": True},
        {"tag_name": "v0.2.0", "draft": False, "prerelease": False},
        {"tag_name": "v0.4.0", "draft": True, "prerelease": False},
    ]
    found["/repos/eribertocz/mergus/releases"] = [{"tag_name": "v0.7.0", "draft": False, "prerelease": True}]
    return found


class ReleasesTest(unittest.TestCase):
    def setUp(self):
        self.checked = []

    def check(self, module, version):
        self.checked.append((module, version))
        return 1, "ok DLV-2\nfailed DLV-4\n", '{\n  "module": "ceyx"\n}\n'

    def test_cin_3_1_every_published_release_not_yet_checked_is_checked_pre_releases_included(self):
        client = StubClient(answers(["Delivery check: ceyx 0.2.0"]))
        opened = releases.check_new_releases(client, self.check)
        self.assertEqual(self.checked, [("mergus", "0.7.0"), ("ceyx", "0.3.0")])
        self.assertEqual(opened, ["Delivery check: mergus 0.7.0", "Delivery check: ceyx 0.3.0"])

    def test_cin_3_1_a_release_is_checked_when_an_issue_of_its_title_exists_open_or_closed(self):
        client = StubClient(answers(["Delivery check: ceyx 0.2.0", "Delivery check: ceyx 0.3.0", "Delivery check: mergus 0.7.0"]))
        self.assertEqual(releases.check_new_releases(client, self.check), [])
        self.assertEqual([method for method, _, _ in client.requests], ["GET"] * (1 + len(releases.MODULES)))

    def test_cin_3_1_the_modules_are_the_five_of_cmp_6_without_ornis(self):
        self.assertEqual(releases.MODULES, ("mergus", "menura", "accipiter", "ceyx", "nucifraga"))

    def test_cin_3_1_the_issue_is_titled_labelled_and_holds_the_exit_code_the_output_and_the_report(self):
        client = StubClient(answers(["Delivery check: ceyx 0.2.0", "Delivery check: ceyx 0.3.0"]))
        releases.check_new_releases(client, self.check)
        method, path, body = next(request for request in client.requests if request[0] == "POST")
        self.assertEqual((method, path), ("POST", "/repos/eribertocz/ornis/issues"))
        self.assertEqual(body["title"], "Delivery check: mergus 0.7.0")
        self.assertEqual(body["labels"], ["cross-module"])
        self.assertEqual(body["body"], 'Exit code: 1\n\n```\nok DLV-2\nfailed DLV-4\n```\n\n```json\n{\n  "module": "ceyx"\n}\n```\n')

    def test_dlv_14_9_the_check_runs_with_release_on_the_published_release(self):
        with tempfile.TemporaryDirectory() as directory:
            program = pathlib.Path(directory, "ornis-delivery")
            program.write_text(
                f"#!{sys.executable}\nimport sys, pathlib\n"
                "pathlib.Path(sys.argv[sys.argv.index('--report') + 1]).write_text('{}\\n')\n"
                "print(' '.join(sys.argv[1:5]))\nsys.exit(1)\n",
                encoding="utf-8",
            )
            program.chmod(0o755)
            self.assertEqual(releases.run_check(program, "ceyx", "0.2.0"), (1, "check --release ceyx 0.2.0\n", "{}\n"))

    def test_dlv_14_13_without_a_report_the_json_block_is_empty(self):
        self.assertEqual(releases.body(2, "", ""), "Exit code: 2\n\n```\n```\n\n```json\n```\n")


if __name__ == "__main__":
    unittest.main()
