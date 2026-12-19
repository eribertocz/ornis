import unittest

import scope

SCOPE = """# An invented scope.

spec/
AGENTS.md
.github/specification-scope.txt
"""


class ScopeTest(unittest.TestCase):
    def setUp(self):
        self.entries = scope.parse_scope(SCOPE)

    def test_flu_5_3_specification_branch_inside_the_scope_passes(self):
        changed = ["AGENTS.md", "spec/README.md", "spec/engineering/standards.md"]
        self.assertEqual(scope.problems("spec/topic", changed, self.entries), [])

    def test_flu_5_3_specification_branch_outside_the_scope_fails(self):
        changed = ["spec/README.md", "justfile"]
        self.assertEqual(scope.problems("spec/topic", changed, self.entries), ["outside the specification scope: justfile"])

    def test_flu_5_3_implementation_branch_outside_the_scope_passes(self):
        changed = ["justfile", "scripts/checks/scope.py", "spec.txt", "AGENTS.md.orig"]
        self.assertEqual(scope.problems("issue-7-checks", changed, self.entries), [])

    def test_flu_5_3_implementation_branch_inside_the_scope_fails(self):
        changed = ["justfile", "spec/README.md", ".github/specification-scope.txt"]
        self.assertEqual(
            scope.problems("issue-7-checks", changed, self.entries),
            ["inside the specification scope: spec/README.md", "inside the specification scope: .github/specification-scope.txt"],
        )

    def test_flu_5_3_other_branch_fails(self):
        self.assertEqual(len(scope.problems("feature", ["justfile"], self.entries)), 1)


if __name__ == "__main__":
    unittest.main()
