import argparse
import io
import pathlib
import re
import tempfile
import unittest

import fuzz


class FuzzTest(unittest.TestCase):
    def test_tst_2_no_target_prints_zero_targets(self):
        with tempfile.TemporaryDirectory() as directory:
            stream = io.StringIO()
            self.assertEqual(fuzz.run_all(pathlib.Path(directory), lambda command: (0, ""), stream), 0)
            self.assertEqual(stream.getvalue(), "ok fuzz: 0 targets\n")

    def test_tst_2_every_target_runs_for_60_seconds(self):
        with tempfile.TemporaryDirectory() as directory:
            targets = pathlib.Path(directory, "fuzz", "fuzz_targets")
            targets.mkdir(parents=True)
            for name in ("sheet", "archive"):
                (targets / f"{name}.rs").write_text("// An invented target.\n", encoding="utf-8")
            commands = []
            stream = io.StringIO()
            status = fuzz.run_all(pathlib.Path(directory), lambda command: (commands.append(command), (0, ""))[1], stream)
            self.assertEqual(status, 0)
            self.assertEqual(stream.getvalue(), "ok fuzz: 2 targets\n")
            self.assertEqual([command[4] for command in commands], ["archive", "sheet"])
            self.assertTrue(all(command[-1] == "-max_total_time=60" for command in commands))

    def test_tst_2_a_failing_target_fails_the_check(self):
        with tempfile.TemporaryDirectory() as directory:
            targets = pathlib.Path(directory, "fuzz", "fuzz_targets")
            targets.mkdir(parents=True)
            (targets / "sheet.rs").write_text("// An invented target.\n", encoding="utf-8")
            stream = io.StringIO()
            self.assertEqual(fuzz.run_all(pathlib.Path(directory), lambda command: (1, "crash found"), stream), 1)
            self.assertEqual(stream.getvalue(), "failed fuzz\n  sheet: crash found\n")

    def test_tst_2_the_parts_together_are_every_target_each_once(self):
        root = pathlib.Path(__file__).resolve().parents[3]
        for names in ([], ["a"], ["a", "b"], [f"target-{number:02}" for number in range(42)], fuzz.targets(root)):
            for count in (1, 2, 3, 5):
                parts = [fuzz.targets_of(names, (which, count)) for which in range(1, count + 1)]
                self.assertEqual(sorted(name for part in parts for name in part), names)
                sizes = [len(part) for part in parts]
                self.assertLessEqual(max(sizes) - min(sizes), 1)

    def test_tst_2_a_part_runs_only_its_targets(self):
        with tempfile.TemporaryDirectory() as directory:
            targets = pathlib.Path(directory, "fuzz", "fuzz_targets")
            targets.mkdir(parents=True)
            for name in "abcde":
                (targets / f"{name}.rs").write_text("// An invented target.\n", encoding="utf-8")
            commands = []
            stream = io.StringIO()
            runner = lambda command: (commands.append(command), (0, ""))[1]  # noqa: E731
            self.assertEqual(fuzz.run_all(pathlib.Path(directory), runner, stream, (2, 3)), 0)
            self.assertEqual([command[4] for command in commands], ["b", "e"])
            self.assertEqual(stream.getvalue(), "ok fuzz: 2 targets\n")

    def test_tst_2_a_part_that_does_not_exist_is_refused(self):
        self.assertEqual(fuzz.part("2/3"), (2, 3))
        for wrong in ("", "2", "0/3", "4/3", "1/0", "-1/3", "a/3", "1/3/3"):
            with self.assertRaises(argparse.ArgumentTypeError, msg=wrong):
                fuzz.part(wrong)

    def test_cin_1_ci_runs_every_part_and_leaves_no_other_recipe_out(self):
        workflow = pathlib.Path(__file__).resolve().parents[3] / ".github" / "workflows" / "ci.yml"
        text = workflow.read_text(encoding="utf-8")
        parts, count = re.search(r"part: \[([0-9, ]+)\]", text), re.search(r"fuzz\.py --part \S+ ?\S* ?\S*/([0-9]+)", text)
        listed = [int(which) for which in parts.group(1).split(",")]
        self.assertEqual(listed, list(range(1, int(count.group(1)) + 1)))
        self.assertEqual(re.findall(r"just check\b([^;\n]*)", text), [" fuzz"])


if __name__ == "__main__":
    unittest.main()
