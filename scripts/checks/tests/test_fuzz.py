import io
import pathlib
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


if __name__ == "__main__":
    unittest.main()
