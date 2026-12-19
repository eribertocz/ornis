import unittest

import branch


class BranchTest(unittest.TestCase):
    def test_flu_3_3_implementation_and_specification_names_pass(self):
        for name in ("issue-7-repository-checks", "issue-12-sheet", "spec/initial-specification", "main"):
            self.assertEqual(branch.problems(name), [], name)

    def test_flu_3_3_any_other_name_fails(self):
        for name in ("feature/checks", "issue-checks", "issue-0-x", "issue-7-", "spec/", "spec/Topic", "claude/x"):
            self.assertEqual(len(branch.problems(name)), 1, name)


if __name__ == "__main__":
    unittest.main()
