import datetime
import json
import pathlib
import unittest

import board
import runs
import schema
import watch
from tests.support import StubClient, row

ROOT = pathlib.Path(__file__).resolve().parents[3]
TODAY = datetime.date(2026, 12, 20)
SCHEMA = (ROOT / "spec" / "contracts" / "schemas" / "dependencies-1.schema.json").read_text(encoding="utf-8")
COUNTS = {module: (index, 2 * index) for index, module in enumerate(board.MODULES)}
PLANS = [
    {"module": "ornis", "versions": [{"version": "0.1.0", "date": "2026-12-23", "theme": "Delivery"}, {"version": "0.2.0", "date": "2026-12-28", "theme": "Identity"}, {"version": "0.3.0", "date": "2026-12-30"}], "source": "https://github.com/eribertocz/ornis/blob/main/spec/roadmap.md"},
    {"module": "nucifraga", "versions": [{"version": "0.1.0", "date": None, "theme": "First release"}], "source": "https://github.com/eribertocz/nucifraga/issues/1"},
]
TABLE = {
    "table": 1,
    "versions": PLANS,
    "rows": [
        row("DEP-10", needs="ceyx", promised_date="2026-12-29", needed_by="2026-12-30"),
        row("DEP-2", needs="ornis", promised_date="2026-12-23", needed_by="2026-12-28"),
        row("DEP-9", needs="ceyx", promised_date="2026-12-14", released=True, needed_by=None),
        row("DEP-13", needs="nucifraga", promised_version=None, needed_by=None),
    ],
}


def runs_answers():
    answers = {}
    for module, (running, waiting) in COUNTS.items():
        answers[f"/repos/eribertocz/{module}/actions/runs?status=in_progress&per_page=1"] = {"total_count": running, "workflow_runs": []}
        answers[f"/repos/eribertocz/{module}/actions/runs?status=queued&per_page=1"] = {"total_count": waiting, "workflow_runs": []}
    return answers


class BoardTest(unittest.TestCase):
    def test_cin_3_3_the_board_is_dated_by_the_clock_and_keeps_its_fixed_shape(self):
        text = board.board(TABLE, TODAY, COUNTS)
        self.assertTrue(text.startswith("Updated 2026-12-20 from [`spec/platform/dependencies.json`]("))
        headings = [line for line in text.splitlines() if line.startswith("## ")]
        self.assertEqual(headings, [
            "## Timeline of the versions (DEP-1.6)",
            "## Versions of each module",
            "## What others need from `ornis`",
            "## What others need from `ceyx`",
            "## What others need from `nucifraga`",
            "## Runs of the shared runners (DEP-4.4)",
        ])

    def test_dep_1_6_each_dated_version_is_its_five_days_and_has_its_days_left(self):
        text = board.board(TABLE, TODAY, COUNTS)
        self.assertIn("    section ornis\n    0.1.0 : 2026-12-19, 2026-12-23\n", text)
        self.assertNotIn("section nucifraga", text)
        self.assertIn("<summary><b>ornis</b>: 0.1.0 2026-12-23, 0.2.0 2026-12-28 …</summary>", text)
        self.assertIn("<summary><b>nucifraga</b>: 0.1.0 no date</summary>", text)
        self.assertIn("| 0.1.0 | 2026-12-23 | 3 | Delivery |\n", text)
        self.assertIn("| 0.3.0 | 2026-12-30 | 10 |  |\n", text)
        self.assertIn("| 0.1.0 | no date | — | First release |\n", text)

    def test_dep_3_1_rows_are_grouped_by_the_module_that_must_act_with_their_light(self):
        text = board.board(TABLE, TODAY, COUNTS)
        ceyx = text.split("## What others need from `ceyx`")[1].split("## ")[0]
        self.assertLess(ceyx.index("DEP-9"), ceyx.index("DEP-10"))
        self.assertIn("| 🟢 | DEP-9 | `ornis` 0.3.0 | 0.4.0: A release under C6 1.0 | — | released 0.4.0 on 2026-12-14 |", ceyx)
        self.assertIn("| 🟡 | DEP-10 | `ornis` 0.3.0 | 0.4.0: A release under C6 1.0 | 2026-12-30 | 0.4.0 on 2026-12-29 |", ceyx)
        self.assertIn("| ⚪ | DEP-13 | `ornis` 0.3.0 | 0.4.0: A release under C6 1.0 | — | no version, no date |", text)

    def test_dep_4_4_one_row_per_repository_of_cmp_6_with_counts_from_a_recorded_response(self):
        client = StubClient(runs_answers())
        counts = runs.counts(client, board.MODULES)
        text = board.board(TABLE, TODAY, counts)
        section = text.split("## Runs of the shared runners (DEP-4.4)\n\n")[1]
        self.assertEqual(section.splitlines(), [
            "| Repository | Running | Waiting |",
            "|---|---|---|",
            "| `ornis` | 0 | 0 |",
            "| `mergus` | 1 | 2 |",
            "| `menura` | 2 | 4 |",
            "| `accipiter` | 3 | 6 |",
            "| `ceyx` | 4 | 8 |",
            "| `nucifraga` | 5 | 10 |",
        ])
        self.assertTrue(all(method == "GET" for method, _, _ in client.requests))

    def test_cin_3_3_the_table_is_validated_and_the_board_rewritten(self):
        answers = runs_answers()
        answers["/repos/eribertocz/ornis/issues?state=open"] = [{"number": 28, "title": "Platform dependencies"}, {"number": 29, "title": "Platform dependencies", "pull_request": {}}]
        client = StubClient(answers)
        self.assertEqual(watch.update_board(client, TODAY, json.dumps(TABLE), SCHEMA), [])
        method, path, body = client.requests[-1]
        self.assertEqual((method, path), ("PATCH", "/repos/eribertocz/ornis/issues/28"))
        self.assertEqual(body["body"], board.board(TABLE, TODAY, COUNTS))

    def test_cin_3_3_an_invalid_table_rewrites_nothing(self):
        invalid = dict(TABLE, rows=[dict(TABLE["rows"][0], light="green")])
        client = StubClient({})
        self.assertEqual(watch.update_board(client, TODAY, json.dumps(invalid), SCHEMA), ["/rows/0/light: not allowed"])
        self.assertEqual(client.requests, [])

    def test_cin_3_3_the_dependencies_of_the_repository_are_valid(self):
        table = json.loads((ROOT / "spec" / "platform" / "dependencies.json").read_text(encoding="utf-8"))
        self.assertEqual(schema.validation_errors(json.loads(SCHEMA), table), [])

    def test_cin_3_3_the_schema_keywords_are_all_known(self):
        with self.assertRaises(schema.SchemaUnsupported):
            schema.validation_errors({"type": "object", "maximum": 3}, {})
        self.assertEqual(schema.validation_errors({"oneOf": [{"type": "null"}, {"type": "string", "pattern": "^a"}]}, "b"), [": matches 0 of the choices of oneOf, not 1"])


if __name__ == "__main__":
    unittest.main()
