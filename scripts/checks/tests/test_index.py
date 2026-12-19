import subprocess
import sys
import unittest

import index
import references
import specification_index
from tests import support

RULES = """# Conventions

## CNV-2 Rule identifiers

- **CNV-2.1.** Every rule has an identifier.
- **CNV-2.2.** Every rule has a test, as CNV-2.1 says.
"""


def build(root):
    subprocess.run([sys.executable, "-I", str(specification_index.SCRIPT)], cwd=root, check=False, capture_output=True)


class SpecificationIndexTest(unittest.TestCase):
    def setUp(self):
        self.invented = support.InventedRepository()
        self.addCleanup(self.invented.close)
        self.invented.commit({"spec/README.md": RULES}, "docs: rules (#1)")
        build(self.invented.root)

    def problems(self, check):
        return check.problems(specification_index.run_check(self.invented.root))

    def test_cnv_2_1_current_index_without_duplicates_passes(self):
        self.assertEqual(self.problems(index), [])

    def test_cnv_2_1_identifier_defined_twice_fails_index(self):
        (self.invented.root / "spec" / "other.md").write_text("- **CNV-2.1.** Again.\n", encoding="utf-8")
        build(self.invented.root)
        self.assertEqual(self.problems(index), ["defined twice: CNV-2.1 in spec/other.md and spec/README.md"])

    def test_cnv_2_1_out_of_date_index_fails_index(self):
        (self.invented.root / "spec" / "other.md").write_text("- **CNV-2.3.** New.\n", encoding="utf-8")
        self.assertEqual(self.problems(index), ["out of date: spec/INDEX.md"])

    def test_cnv_2_1_cited_identifiers_that_are_defined_pass_references(self):
        self.assertEqual(self.problems(references), [])

    def test_cnv_2_1_cited_identifier_not_defined_fails_references_only(self):
        (self.invented.root / "spec" / "other.md").write_text("As CNV-9.4 says.\n", encoding="utf-8")
        build(self.invented.root)
        self.assertEqual(self.problems(references), ["not defined: CNV-9.4 cited in spec/other.md"])
        self.assertEqual(self.problems(index), [])


if __name__ == "__main__":
    unittest.main()
