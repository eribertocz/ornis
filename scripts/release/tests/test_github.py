import io
import json
import unittest

import github


class Recorder:
    """An opener that answers each request from a list and keeps the requests."""

    def __init__(self, answers):
        self.answers = list(answers)
        self.requests = []

    def __call__(self, request, timeout):
        self.requests.append(request)
        return io.BytesIO(json.dumps(self.answers.pop(0)).encode())


class GitHubTest(unittest.TestCase):
    def test_cin_3_1_pages_are_read_until_a_page_is_not_full(self):
        opener = Recorder([[{"n": index} for index in range(100)], [{"n": 100}]])
        items = github.Client("token", opener).pages("/repos/eribertocz/ceyx/releases")
        self.assertEqual(len(items), 101)
        self.assertEqual([request.full_url for request in opener.requests], [
            "https://api.github.com/repos/eribertocz/ceyx/releases?per_page=100&page=1",
            "https://api.github.com/repos/eribertocz/ceyx/releases?per_page=100&page=2",
        ])

    def test_cin_3_1_the_token_goes_only_to_the_github_interface(self):
        opener = Recorder([{"total_count": 0, "check_runs": []}])
        github.Client("secret-token", opener).pages("/repos/o/r/commits/c/check-runs?filter=latest", key="check_runs")
        request = opener.requests[0]
        self.assertTrue(request.full_url.startswith("https://api.github.com/repos/o/r/commits/c/check-runs?filter=latest&per_page=100"))
        self.assertEqual(request.get_header("Authorization"), "Bearer secret-token")

    def test_cin_3_1_a_write_sends_json(self):
        opener = Recorder([{"number": 1}])
        answer = github.Client("token", opener).request("POST", "/repos/o/r/issues", {"title": "t"})
        self.assertEqual(answer, {"number": 1})
        self.assertEqual(opener.requests[0].data, b'{"title": "t"}')
        self.assertEqual(opener.requests[0].get_method(), "POST")


if __name__ == "__main__":
    unittest.main()
