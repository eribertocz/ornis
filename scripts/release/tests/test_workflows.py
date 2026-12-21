import pathlib
import re
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
WORKFLOWS = ROOT / ".github" / "workflows"
USES = re.compile(r"^\s*(?:-\s+)?uses:\s*(\S+)(.*)$", re.M)
PINNED = re.compile(r"[^@\s]+@[0-9a-f]{40}")
VERSION_COMMENT = re.compile(r"^\s+#\s*v[0-9]+(?:\.[0-9]+)*\s*$")


def text(name):
    return (WORKFLOWS / name).read_text(encoding="utf-8")


def job(workflow, name):
    """The text of one job of a workflow, up to the next job."""
    found = re.search(rf"^  {re.escape(name)}:\n(.*?)(?=^  [a-z-]+:\n|\Z)", workflow, re.M | re.S)
    return found.group(1) if found else ""


class ReleaseWorkflowTest(unittest.TestCase):
    def test_cin_2_1_the_release_is_triggered_only_by_a_tag_or_dry_run_on_a_pull_request(self):
        workflow = text("release.yml")
        triggers = workflow.split("\npermissions:")[0]
        self.assertIn('push:\n    tags: ["v*"]', triggers)
        self.assertNotIn("branches", triggers)
        self.assertNotIn("workflow_dispatch", triggers)
        self.assertNotIn("git tag", workflow)

    def test_cin_2_3_the_dry_run_neither_signs_nor_attaches(self):
        workflow = text("release.yml")
        self.assertIn("if: github.event_name == 'push'", job(workflow, "sign"))
        self.assertIn("if: github.event_name == 'push'", job(workflow, "attach"))
        self.assertIn("dry_run.py", job(workflow, "check"))

    def test_cin_2_4_nothing_is_attached_before_the_check_passes(self):
        workflow = text("release.yml")
        attach = job(workflow, "attach")
        self.assertIn("needs: [tag, check, practical-test]", attach)
        self.assertIn("needs.check.result == 'success'", attach)
        self.assertIn("needs: [tag, assemble, sign]", job(workflow, "check"))
        self.assertIn("contents: write", job(workflow, "attach"))
        self.assertEqual(workflow.count("contents: write"), 1)

    def test_prt_5_2_the_practical_test_runs_on_the_tag_of_0_2_0_and_its_results_are_attached(self):
        workflow = text("release.yml")
        practical = job(workflow, "practical-test")
        self.assertIn("needs.tag.outputs.version == '0.2.0'", practical)
        self.assertIn("uses: ./.github/workflows/practical-test.yml", practical)
        self.assertIn("name: practical-test-results", job(workflow, "attach"))

    def test_prt_5_2_the_practical_test_runs_on_pull_requests_that_change_the_program_or_the_pinned_file(self):
        workflow = text("practical-test.yml")
        triggers = workflow.split("\npermissions:")[0]
        for path in ("crates/ornis-practical-test/**", "spec/platform/practical-test.json", "tests/practical-test/**"):
            self.assertIn(f'"{path}"', triggers)
        self.assertIn("workflow_call:", triggers)

    def test_prt_5_1_the_job_runs_on_linux_and_windows_for_each_candidate_and_merges_one_results_file(self):
        workflow = text("practical-test.yml")
        candidate = job(workflow, "candidate")
        self.assertIn("candidate: [pocket-id, rauthy]", candidate)
        self.assertIn("platform: linux-x86-64", candidate)
        self.assertIn("platform: windows-x86-64", candidate)
        self.assertIn("playwright install", candidate)
        self.assertIn("merge.mjs practical-test-results.json", job(workflow, "results"))

    def test_dlv_4_2_each_file_has_its_own_bundle_saved_as_sigstore_json(self):
        sign = job(text("release.yml"), "sign")
        self.assertIn("file: ${{ fromJSON(needs.tag.outputs.signed) }}", sign)
        self.assertIn("subject-path: release/${{ matrix.file }}", sign)
        self.assertIn('"bundle/${FILE}.sigstore.json"', sign)
        self.assertIn("id-token: write", sign)

    def test_cin_2_3_the_programs_are_built_for_every_platform_of_dlv_2_2(self):
        build = job(text("release.yml"), "build")
        for platform in ("linux-x86-64", "linux-arm64", "macos-x86-64", "macos-arm64", "windows-x86-64"):
            self.assertIn(f"platform: {platform}", build)

    def test_cmp_7_1_the_compatibility_files_are_written_by_the_example_publish(self):
        assemble = (ROOT / "scripts" / "release" / "assemble.py").read_text(encoding="utf-8")
        self.assertIn('"--example", "publish"', assemble)
        self.assertTrue((ROOT / "crates" / "ornis-compatibility" / "examples" / "publish.rs").is_file())


class WatchWorkflowTest(unittest.TestCase):
    def test_cin_3_1_the_watch_runs_at_least_daily(self):
        self.assertRegex(text("watch.yml"), r'schedule:\n    - cron: "[0-9]+ [0-9]+ \* \* \*"')

    def test_cin_3_1_the_token_is_read_only_except_issues(self):
        workflow = text("watch.yml")
        writes = re.findall(r"^\s+([a-z-]+): write$", workflow, re.M)
        self.assertEqual(set(writes), {"issues"})
        self.assertIn("permissions:\n  contents: read\n", workflow)


class ContinuousIntegrationTest(unittest.TestCase):
    def test_cin_1_reproducible_builds_twice_in_two_directories_and_compares(self):
        reproducible = job(text("ci.yml"), "reproducible")
        self.assertIn("path: first", reproducible)
        self.assertIn("path: second", reproducible)
        self.assertIn('cmp "${RUNNER_TEMP}/first/ornis-delivery" "${RUNNER_TEMP}/second/ornis-delivery"', reproducible)
        self.assertIn('cmp "${RUNNER_TEMP}/first/ornis-sigstore" "${RUNNER_TEMP}/second/ornis-sigstore"', reproducible)
        self.assertIn('cmp "${RUNNER_TEMP}/first/ornis-practical-test" "${RUNNER_TEMP}/second/ornis-practical-test"', reproducible)

    def test_cin_1_glibc_checks_every_linux_and_macos_platform(self):
        glibc = job(text("ci.yml"), "glibc")
        for platform in ("linux-x86-64", "linux-arm64", "macos-x86-64", "macos-arm64"):
            self.assertIn(f"platform: {platform}", glibc)
        self.assertIn("scripts/release/glibc.py", glibc)


class PinnedActionsTest(unittest.TestCase):
    def test_cin_1_3_every_action_of_release_and_watch_is_pinned_by_full_commit(self):
        for name in ("release.yml", "watch.yml", "ci.yml", "practical-test.yml"):
            # A workflow of this repository (`./.github/workflows/…`) runs at the commit of the caller.
            used = [(action, rest) for action, rest in USES.findall(text(name)) if not action.startswith("./.github/workflows/")]
            unpinned = [action for action, rest in used if not (PINNED.fullmatch(action) and VERSION_COMMENT.match(rest))]
            self.assertEqual(unpinned, [], name)


if __name__ == "__main__":
    unittest.main()
