import json
import pathlib
import tempfile
import unittest

import label

ISSUES = {7: ["impl"], 8: ["spec", "spec-defect"], 9: ["spec", "impl"], 10: ["spec-defect"]}


def read_labels(number):
    return ISSUES[number]


class LabelTest(unittest.TestCase):
    def test_flu_4_1_issue_with_exactly_one_assigning_label_passes(self):
        self.assertEqual(label.problems("## Issue\n\nCloses #7\n", read_labels), [])
        self.assertEqual(label.problems("Fixes #8, resolves #7", read_labels), [])

    def test_flu_4_1_issue_with_both_or_neither_label_fails(self):
        self.assertEqual(
            label.problems("Closes #9", read_labels), ["issue #9 needs exactly one of spec and impl, has: impl, spec"]
        )
        self.assertEqual(
            label.problems("Closes #10", read_labels), ["issue #10 needs exactly one of spec and impl, has: none"]
        )

    def test_flu_4_1_pull_request_that_closes_no_issue_fails(self):
        for body in ("Closes #", "About #7", "", None):
            self.assertEqual(label.problems(body, read_labels), ["the pull request closes no issue"])

    def test_flu_4_1_the_pull_request_is_read_from_the_event(self):
        with tempfile.TemporaryDirectory() as directory:
            event = pathlib.Path(directory) / "event.json"
            event.write_text(json.dumps({"pull_request": {"body": "Closes #7"}}), encoding="utf-8")
            self.assertEqual(label.pull_request({"GITHUB_EVENT_PATH": str(event)}), {"body": "Closes #7"})
        self.assertIsNone(label.pull_request({}))
        self.assertEqual(label.collect({}), [])


if __name__ == "__main__":
    unittest.main()
