import unittest

import co_author
import repository
from tests import support

TRAILER = "Co-Authored-By: An Assistant <assistant@example.invalid>"


class CoAuthorTest(unittest.TestCase):
    def test_flu_3_4_commit_with_trailer_passes(self):
        message = f"feat(check): add a check (#7)\n\nWhy it changed.\n\n{TRAILER}\nOther-Trailer: value"
        self.assertEqual(co_author.problems([("a" * 40, message)]), [])

    def test_flu_3_4_commit_without_trailer_fails(self):
        for message in ("feat(check): add a check (#7)", f"{TRAILER}", "fix: x (#7)\n\nCo-Authored-By:\n"):
            self.assertEqual(co_author.problems([("b" * 40, message)]), ["no Co-Authored-By trailer: bbbbbbbbbbbb"])

    def test_flu_3_4_commits_of_the_branch_are_read_from_git(self):
        invented = support.InventedRepository()
        self.addCleanup(invented.close)
        invented.git("checkout", "-q", "-b", "issue-7-checks")
        invented.commit({"a.txt": "a\n"}, f"feat: a (#7)\n\n{TRAILER}")
        invented.commit({"b.txt": "b\n"}, "feat: b (#7)")
        commits = repository.commit_messages(invented.root, {"GITHUB_BASE_REF": "main"})
        self.assertEqual([message.splitlines()[0] for _, message in commits], ["feat: a (#7)", "feat: b (#7)"])
        self.assertEqual(len(co_author.problems(commits)), 1)


if __name__ == "__main__":
    unittest.main()
