import hashlib
import json
import pathlib
import re
import tempfile
import unittest

import advisories
import published
from tests.support import StubClient

ROOT = pathlib.Path(__file__).resolve().parents[3]
ISSUES = "/repos/eribertocz/ornis/issues?state=all"
OF_TAR = "GHSA-aaaa-bbbb-cccc"
OF_CEYX = "GHSA-dddd-eeee-ffff"
OF_PROVIDER = "GHSA-2222-3333-4444"
BILL = {
    "components": [
        {"name": "tar", "purl": "pkg:cargo/tar@0.4.38"},
        {"name": "std"},
        {"name": "group", "components": [{"name": "inside", "purl": "pkg:npm/%40scope/inside@1.0.0?arch=x"}]},
    ]
}


def digest(content):
    return hashlib.sha256(content).hexdigest()


class Releases:
    """The files that an invented Ceyx published."""

    def __init__(self, bill=BILL):
        self.bill = json.dumps(bill).encode()
        entry = {"name": "ceyx-0.4.0-linux-x86-64.cdx.json", "role": "bill_of_materials", "sha256": digest(self.bill)}
        archive = {"name": "ceyx-0.4.0-linux-x86-64.tar.gz", "role": "archive", "sha256": "0" * 64}
        self.sheet = json.dumps({"files": [archive, entry]}).encode()

    def get(self, module, version, name):
        assert (module, version) == ("ceyx", "0.4.0"), name
        return {"ceyx-0.4.0-release.json": self.sheet, "ceyx-0.4.0-linux-x86-64.cdx.json": self.bill}.get(name)


def table(files, statuses=("current",)):
    provider = {"name": "pocket-id", "version": "3.3.0", "signer": "https://github.com/pocket-id/pocket-id/.github/workflows/release.yml@refs/tags/v3.3.0"}
    row = {"modules": {"ceyx": "0.4.0"}, "sheets": {"ceyx": digest(files.sheet)}, "bundled_provider": provider}
    return {"rows": [{"status": status, **row} for status in statuses]}


def client(existing=(), of_tar=(OF_TAR,)):
    def own(identifier, span):
        return {"ghsa_id": identifier, "summary": "a text of somebody", "vulnerabilities": [{"vulnerable_version_range": span}]}

    return StubClient(
        {
            ISSUES: [{"title": title} for title in existing],
            "/advisories?ecosystem=rust&affects=tar%400.4.38&per_page=100": [{"ghsa_id": one, "summary": "a text"} for one in of_tar],
            "/advisories?ecosystem=npm&affects=%40scope%2Finside%401.0.0&per_page=100": [],
            "/repos/eribertocz/ceyx/security-advisories?state=published&per_page=100": [own(OF_CEYX, ">= 0.3.0, < 0.4.1"), own("GHSA-9999-9999-9999", "< 0.4.0")],
            "/repos/pocket-id/pocket-id/security-advisories?state=published&per_page=100": [own(OF_PROVIDER, "<= 3.3.0")],
        }
    )


TITLES = [f"Advisory: {OF_TAR} in ceyx 0.4.0", f"Advisory: {OF_CEYX} in ceyx 0.4.0", f"Advisory: {OF_PROVIDER} in pocket-id 3.3.0"]


class AdvisoriesTest(unittest.TestCase):
    def setUp(self):
        self.files = Releases()

    def opened(self, stub, **more):
        return advisories.open_new(stub, table(self.files, **more), self.files.get)

    def test_cmp_5_2_an_invented_advisory_of_a_component_of_the_module_and_of_the_provider_opens_an_issue(self):
        stub = client()
        self.assertEqual(self.opened(stub), TITLES)
        posts = [(path, body) for method, path, body in stub.requests if method == "POST"]
        # Only the identifier, the module and its version: no text that somebody else wrote.
        self.assertEqual(posts, [("/repos/eribertocz/ornis/issues", {"title": title}) for title in TITLES])

    def test_cmp_5_2_case_11_the_same_advisory_on_two_days_with_its_issue_closed_is_one_issue(self):
        first = self.opened(client())
        # The list has the closed ones too, and says nothing of it.
        self.assertEqual(self.opened(client(existing=first)), [])

    def test_cmp_5_2_a_release_of_two_rows_is_one_issue_and_a_withdrawn_row_none(self):
        self.assertEqual(self.opened(client(), statuses=("current", "superseded", "withdrawn")), TITLES)
        stub = client()
        self.assertEqual(self.opened(stub, statuses=("withdrawn",)), [])
        self.assertEqual(stub.requests, [])

    def test_cmp_5_2_what_is_not_the_file_of_the_row_stops_the_watch(self):
        row = table(self.files)
        self.files.sheet += b" "
        with self.assertRaises(published.Unexpected):
            advisories.open_new(client(), row, self.files.get)
        self.files = Releases()
        row = table(self.files)
        self.files.bill = b"{}"
        with self.assertRaises(published.Unexpected):
            advisories.open_new(client(), row, self.files.get)
        with self.assertRaises(published.Unexpected):
            advisories.open_new(client(), row, lambda *_: None)

    def test_cmp_5_2_an_identifier_that_is_none_reaches_no_issue(self):
        stub = client(of_tar=("GHSA-aaaa-bbbb-cccc @everybody",))
        with self.assertRaises(published.Unexpected):
            self.opened(stub)
        self.assertNotIn("POST", [method for method, _, _ in stub.requests])

    def test_cmp_5_2_a_page_that_is_full_is_asked_again_in_halves(self):
        many = [{"ghsa_id": f"GHSA-aaaa-aaaa-{number:04}"} for number in range(100)]
        asked = "/advisories?ecosystem=rust&affects={}&per_page=100"
        stub = StubClient({asked.format("a%401%2Cb%402"): many, asked.format("a%401"): many[:60], asked.format("b%402"): many[40:99]})
        self.assertEqual(len(advisories.advisories_of(stub, "rust", [("a", "1"), ("b", "2")])), 99)
        with self.assertRaises(ValueError):
            advisories.advisories_of(StubClient({asked.format("a%401"): many}), "rust", [("a", "1")])

    def test_cmp_5_2_the_ranges_of_an_advisory(self):
        for version, span, expected in (
            ("0.4.0", ">= 0.3.0, < 0.4.1", True),
            ("0.4.1", ">= 0.3.0, < 0.4.1", False),
            ("0.4.1-rc.1", "< 0.4.1", True),
            ("0.4.0-rc.10", "> 0.4.0-rc.9", True),
            ("0.10.0", "< 0.9.0", False),
            ("1.0.0", "= 1.0.0", True),
            ("1.0.1", "1.0.0", False),
            ("1.0.0", "<= 1", True),
            # What cannot be read is told, never left out.
            ("1.0.0", None, True),
            ("1.0.0", "before the last one", True),
        ):
            self.assertEqual(advisories.is_affected(version, span), expected, (version, span))

    def test_cmp_5_2_the_packages_of_a_bill(self):
        self.assertEqual(advisories.package("pkg:golang/golang.org/x/net@v0.17.0"), ("go", "golang.org/x/net", "0.17.0"))
        self.assertEqual(advisories.package("pkg:maven/org.example/one@1.0"), ("maven", "org.example:one", "1.0"))
        for other in ("", "pkg:cargo/tar", "pkg:generic/openssl@3.0.0"):
            self.assertIsNone(advisories.package(other))

    def test_cmp_5_2_cin_3_2_it_runs_each_day_and_its_token_writes_only_issues(self):
        workflow = (ROOT / ".github" / "workflows" / "advisories.yml").read_text(encoding="utf-8")
        self.assertRegex(workflow, r'schedule:\n    - cron: "[0-9]+ [0-9]+ \* \* \*"')
        self.assertEqual(re.findall(r"^ *permissions:.*\n(?:^ +[a-z-]+: (?:read|write|none)\n)+", workflow, re.M), ["permissions:\n  issues: write\n"])
        actions = re.findall(r"uses: (\S+)", workflow)
        self.assertTrue(actions and all(re.fullmatch(r"[^@]+@[0-9a-f]{40}", action) for action in actions))


class PublishedSheetsTest(unittest.TestCase):
    def test_cmp_2_5_the_sheet_of_each_row_that_is_not_withdrawn_is_left_for_the_check(self):
        files = Releases()
        for status, expected in (("current", ["ceyx-0.4.0-release.json"]), ("withdrawn", [])):
            with tempfile.TemporaryDirectory() as directory:
                source, sheets = pathlib.Path(directory, "table.json"), pathlib.Path(directory, "sheets")
                sheets.mkdir()
                source.write_text(json.dumps(table(files, (status,))), encoding="utf-8")
                self.assertEqual(published.main([str(source), str(sheets)], files.get), 0)
                self.assertEqual([path.name for path in sheets.iterdir()], expected)

    def test_cmp_1_5_case_15_a_row_that_does_not_name_the_sheet_of_a_module_stops_it(self):
        for change in (lambda row: row.pop("sheets"), lambda row: row["sheets"].pop("ceyx")):
            without = table(Releases())
            change(without["rows"][0])
            with self.assertRaises(KeyError):
                published.releases_of(without)

    def test_cmp_2_5_the_check_runs_on_each_change_of_the_table_and_stops_a_release(self):
        workflow = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
        self.assertIn('- "compatibility/**"', workflow.split("\npermissions:")[0])
        job = re.search(r"^  table:\n(.*?)(?=^  [a-z-]+:\n)", workflow, re.M | re.S).group(1)
        self.assertIn("scripts/watch/published.py", job)
        self.assertIn("--example check", job)
        self.assertNotIn("if:", job)
        self.assertIn("  build:\n    needs: [tag, table]\n", workflow)


if __name__ == "__main__":
    unittest.main()
