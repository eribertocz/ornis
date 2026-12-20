"""Helpers of the tests of the release and watch scripts: a stub of the GitHub interface."""

import json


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
