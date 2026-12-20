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
JUSTFILE_RECIPE_LOOP = re.compile(r"^\s*for recipe in ([a-z_ -]+); do$", re.M)


def loop_names(pattern, text):
    """The names of the first loop of a justfile that matches a pattern."""
    loop = pattern.search(text)
    return set(loop.group(1).split()) if loop else set()


def missing_from_justfile(text, scripts):
    """The check scripts that the `check` recipe of a justfile runs neither directly nor as a recipe."""
    run = loop_names(JUSTFILE_LOOP, text) | loop_names(JUSTFILE_RECIPE_LOOP, text)
    return sorted(name for name, file_name in scripts.items() if file_name.removesuffix(".py") not in run)


def repository_scripts_that_need_cargo(text):
    """The scripts of the `repository` recipe of a justfile that call `cargo`."""
    return sorted(
        name
        for name in loop_names(JUSTFILE_LOOP, text)
        if "cargo" in (CHECKS_DIRECTORY / f"{name}.py").read_text(encoding="utf-8")
    )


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

    def test_cin_1_1_tst_2_the_repository_recipe_runs_no_check_that_needs_cargo(self):
        justfile = (ROOT / "justfile").read_text(encoding="utf-8")
        self.assertEqual(repository_scripts_that_need_cargo(justfile), [])
        self.assertIn("fuzz", loop_names(JUSTFILE_RECIPE_LOOP, justfile))
        self.assertEqual(repository_scripts_that_need_cargo("repository:\n    for script in branch fuzz; do\n"), ["fuzz"])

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
