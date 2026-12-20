"""Helpers of the tests of the watch: a stub of the GitHub interface and invented rows."""

import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "release"))


class StubClient:
    """Answers recorded for each path; every request is kept in `requests`."""

    def __init__(self, answers):
        self.answers = answers
        self.requests = []

    def get(self, path):
        self.requests.append(("GET", path, None))
        return json.loads(json.dumps(self.answers[path]))

    def pages(self, path, key=None):
        answer = self.get(path)
        return answer[key] if key else answer

    def request(self, method, path, body=None):
        if method == "GET":
            return self.get(path)
        self.requests.append((method, path, body))
        return {}


def row(identifier="DEP-1", needed_by="2027-01-20", promised_date=None, released=False, needs="ceyx", promised_version="0.4.0"):
    """An invented row of `dependencies.json`."""
    return {
        "id": identifier,
        "needer": {"module": "ornis", "version": "0.3.0"},
        "needs": {"module": needs, "version": "0.4.0", "what": "A release under C6 1.0"},
        "needed_by": None if needed_by is None else {"date": needed_by, "basis": "target"},
        "promised": {"version": promised_version, "date": promised_date, "released": released},
        "source": "https://github.com/eribertocz/ceyx/issues/1",
    }
