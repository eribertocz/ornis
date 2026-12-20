"""The daily watch of the platform (CIN-3.1, CIN-3.3).

Usage:
  `python3 -I scripts/watch/watch.py releases <ornis-delivery>` checks every published release
  of the modules not checked yet and opens one issue for each (`releases.py`);
  `python3 -I scripts/watch/watch.py board` validates `spec/platform/dependencies.json`,
  computes the light of every row for the date of the day and rewrites the description of the
  issue `Platform dependencies` (`board.py`), with the runs of the shared runners (`runs.py`).

It writes only issues of this repository.
"""

import json
import pathlib
import sys

DIRECTORY = pathlib.Path(__file__).resolve().parent
ROOT = DIRECTORY.parent.parent
sys.path.insert(0, str(DIRECTORY))
sys.path.insert(1, str(ROOT / "scripts" / "release"))
import board  # noqa: E402  (the directories of the scripts are added just above)
import clock  # noqa: E402
import github  # noqa: E402
import releases  # noqa: E402
import runs  # noqa: E402
import schema  # noqa: E402

TABLE = ROOT / "spec" / "platform" / "dependencies.json"
SCHEMA = ROOT / "spec" / "contracts" / "schemas" / "dependencies-1.schema.json"
BOARD_TITLE = "Platform dependencies"


class BoardMissing(Exception):
    """There is not exactly one open issue titled `Platform dependencies`."""


def board_number(client):
    """The number of the one open issue titled `Platform dependencies`."""
    issues = client.pages(f"/repos/{releases.OWNER}/{releases.REPOSITORY}/issues?state=open")
    found = [issue["number"] for issue in issues if issue["title"] == BOARD_TITLE and "pull_request" not in issue]
    if len(found) != 1:
        raise BoardMissing(f"{len(found)} open issues are titled {BOARD_TITLE}")
    return found[0]


def update_board(client, today, table_text, schema_text):
    """Validates the table and rewrites the board; returns the errors of the table, if any."""
    table = json.loads(table_text)
    errors = schema.validation_errors(json.loads(schema_text), table)
    if errors:
        return errors
    description = board.board(table, today, runs.counts(client, board.MODULES))
    client.request("PATCH", f"/repos/{releases.OWNER}/{releases.REPOSITORY}/issues/{board_number(client)}", {"body": description})
    return []


def main(arguments):
    """Runs the command of the arguments."""
    client = github.Client()
    if len(arguments) == 2 and arguments[0] == "releases":
        program = pathlib.Path(arguments[1]).resolve()
        for name in releases.check_new_releases(client, lambda module, version: releases.run_check(program, module, version)):
            print(f"opened {name}")
        return 0
    if arguments == ["board"]:
        errors = update_board(client, clock.today(), TABLE.read_text(encoding="utf-8"), SCHEMA.read_text(encoding="utf-8"))
        for error in errors:
            print(error, file=sys.stderr)
        return 1 if errors else 0
    print(__doc__.strip(), file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
