import pathlib
import tempfile
import unittest

import tag
from tests.support import StubClient

REPOSITORY = "eribertocz/ornis"
COMMIT = "0123456789abcdef0123456789abcdef01234567"


def client_with(check_runs, own_suite=7):
    return StubClient({
        f"/repos/{REPOSITORY}/actions/runs/99": {"check_suite_id": own_suite},
        f"/repos/{REPOSITORY}/commits/{COMMIT}/check-runs": {"check_runs": check_runs},
    })


def check_run(name, status="completed", conclusion="success", suite=1):
    return {"name": name, "status": status, "conclusion": conclusion, "check_suite": {"id": suite}}


class TagTest(unittest.TestCase):
    def test_cin_2_3_the_version_is_read_from_cargo_toml(self):
        with tempfile.TemporaryDirectory() as directory:
            pathlib.Path(directory, "Cargo.toml").write_text('[workspace.package]\nversion = "0.4.2"\n', encoding="utf-8")
            self.assertEqual(tag.cargo_version(directory), "0.4.2")

    def test_cin_2_3_a_tag_that_matches_cargo_toml_passes(self):
        self.assertEqual(tag.tag_problems("v0.1.0", "0.1.0"), [])

    def test_cin_2_3_a_tag_that_differs_from_cargo_toml_fails(self):
        self.assertEqual(len(tag.tag_problems("v0.1.1", "0.1.0")), 1)
        self.assertEqual(len(tag.tag_problems("0.1.0", "0.1.0")), 1)

    def test_cin_2_3_every_check_green_outside_the_release_run_passes(self):
        runs = [check_run("check"), check_run("platforms", conclusion="skipped"), check_run("tag", status="in_progress", suite=7)]
        self.assertEqual(tag.check_problems(client_with(runs), REPOSITORY, COMMIT, "99"), [])

    def test_cin_2_3_a_failed_or_running_check_fails(self):
        runs = [check_run("check", conclusion="failure"), check_run("report", status="in_progress", conclusion=None)]
        self.assertEqual(
            tag.check_problems(client_with(runs), REPOSITORY, COMMIT, "99"),
            ["the check check is completed failure", "the check report is in_progress"],
        )

    def test_cin_2_3_a_commit_without_any_check_fails(self):
        runs = [check_run("tag", status="in_progress", suite=7)]
        self.assertEqual(len(tag.check_problems(client_with(runs), REPOSITORY, COMMIT, "99")), 1)

    def test_cin_2_3_a_commit_outside_main_fails(self):
        problems = tag.verify(f"v{tag.cargo_version()}", COMMIT, REPOSITORY, "99", client_with([check_run("check")]), lambda _: False)
        self.assertEqual(problems, [f"the commit {COMMIT} is not on main"])

    def test_cin_2_3_a_tag_on_main_with_green_checks_passes(self):
        problems = tag.verify(f"v{tag.cargo_version()}", COMMIT, REPOSITORY, "99", client_with([check_run("check")]), lambda _: True)
        self.assertEqual(problems, [])


if __name__ == "__main__":
    unittest.main()
