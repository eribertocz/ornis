import io
import pathlib
import re
import unittest

import repository

CHECKS_DIRECTORY = pathlib.Path(repository.__file__).resolve().parent
ROOT = CHECKS_DIRECTORY.parent.parent
CHECK_NAME = re.compile(r'^CHECK = "([a-z-]+)"$', re.M)
USES = re.compile(r"^\s*(?:-\s+)?uses:\s*(\S+)(.*)$", re.M)
PINNED = re.compile(r"[^@\s]+@[0-9a-f]{40}")
VERSION_COMMENT = re.compile(r"^\s+#\s*v[0-9]+(?:\.[0-9]+)*\s*$")


def check_scripts():
    """Every check script, by the check name it reports, and its file name."""
    scripts = {}
    for path in sorted(CHECKS_DIRECTORY.glob("*.py")):
        found = CHECK_NAME.search(path.read_text(encoding="utf-8"))
        if found:
            scripts[found.group(1)] = path.name
    return scripts


JUSTFILE_LOOP = re.compile(r"^\s*for script in ([a-z_ ]+); do$", re.M)


def missing_from_justfile(text, scripts):
    """The check scripts that the `check` recipe of a justfile does not run."""
    loop = JUSTFILE_LOOP.search(text)
    run = set(loop.group(1).split()) if loop else set()
    return sorted(name for name, file_name in scripts.items() if file_name.removesuffix(".py") not in run)


def unpinned_actions(workflow):
    """Every action of a workflow not pinned by full commit with its version in a comment."""
    return [
        action for action, rest in USES.findall(workflow) if not (PINNED.fullmatch(action) and VERSION_COMMENT.match(rest))
    ]


class ContinuousIntegrationTest(unittest.TestCase):
    def test_cin_1_1_report_prints_one_line_and_only_the_failing_detail(self):
        stream = io.StringIO()
        self.assertEqual(repository.report("branch", [], stream), 0)
        self.assertEqual(stream.getvalue(), "ok branch\n")
        stream = io.StringIO()
        self.assertEqual(repository.report("scope", ["inside the specification scope: x"], stream), 1)
        self.assertEqual(stream.getvalue(), "failed scope\n  inside the specification scope: x\n")

    def test_cin_1_1_an_error_is_a_failed_check(self):
        def broken():
            raise RuntimeError("git failed")

        stream = io.StringIO()
        self.assertEqual(repository.run("invented", broken, stream), 1)
        self.assertEqual(stream.getvalue(), "failed invented\n  git failed\n")

    def test_cin_1_1_just_check_runs_every_check(self):
        scripts = check_scripts()
        self.assertEqual(
            sorted(scripts),
            sorted(
                ["agent-settings", "branch", "co-author", "fuzz", "index", "label", "language", "references", "scope", "size", "unsafe"]
            ),
        )
        self.assertEqual(missing_from_justfile((ROOT / "justfile").read_text(encoding="utf-8"), scripts), [])
        self.assertEqual(missing_from_justfile("check:\n    for script in branch scope; do\n", scripts)[0], "agent-settings")

    def test_cin_1_3_actions_pinned_by_full_commit_with_version_pass(self):
        workflow = "steps:\n  - uses: owner/action@" + "0" * 40 + "  # v1.2.3\n"
        self.assertEqual(unpinned_actions(workflow), [])
        self.assertEqual(unpinned_actions((ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")), [])

    def test_cin_1_3_actions_not_pinned_or_without_version_fail(self):
        workflow = (
            "steps:\n  - uses: owner/action@v1\n  - uses: owner/other@" + "1" * 40 + "\n"
            "  - uses: owner/short@abc1234  # v1\n"
        )
        self.assertEqual(unpinned_actions(workflow), ["owner/action@v1", "owner/other@" + "1" * 40, "owner/short@abc1234"])


if __name__ == "__main__":
    unittest.main()
