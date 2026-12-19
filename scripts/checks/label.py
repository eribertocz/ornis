"""Check `label` (FLU-4.1): the issue the pull request closes carries exactly one of `spec` and
`impl`.

The pull request comes from the event file of GitHub Actions (`GITHUB_EVENT_PATH`); the issues
it closes are those named in its description by a closing keyword of GitHub (`Closes #12`,
`Fixes #12`, `Resolves #12`, in any of their forms). Each issue is read through the GitHub REST
API with the token of the workflow (`GITHUB_TOKEN`), which is never printed. Outside a pull
request (a push to `main`, or a local run) there is no linked issue, so it passes.
"""

import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)

CHECK = "label"
ASSIGNING = ("spec", "impl")
CLOSING = re.compile(r"\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s*:?\s+#([0-9]+)\b", re.IGNORECASE)
DEFAULT_API = "https://api.github.com"


def closed_issues(body):
    """The numbers of the issues a pull request description closes, without repetition, in order."""
    numbers = []
    for match in CLOSING.finditer(body or ""):
        number = int(match.group(1))
        if number not in numbers:
            numbers.append(number)
    return numbers


def label_problems(number, labels):
    """The problems of one issue whose label names are given."""
    assigned = sorted(name for name in labels if name in ASSIGNING)
    if len(assigned) != 1:
        found = ", ".join(assigned) if assigned else "none"
        return [f"issue #{number} needs exactly one of spec and impl, has: {found}"]
    return []


def problems(body, read_labels):
    """The problems of a pull request description; `read_labels(number)` gives an issue's labels."""
    numbers = closed_issues(body)
    if not numbers:
        return ["the pull request closes no issue"]
    found = []
    for number in numbers:
        found += label_problems(number, read_labels(number))
    return found


def github_labels(environment):
    """A reader of issue labels through the GitHub REST API, for the repository of the workflow."""
    api = environment.get("GITHUB_API_URL") or DEFAULT_API
    repository_name = environment.get("GITHUB_REPOSITORY")
    if not repository_name:
        raise RuntimeError("GITHUB_REPOSITORY is not set")
    token = environment.get("GITHUB_TOKEN", "")

    def read(number):
        request = urllib.request.Request(f"{api}/repos/{repository_name}/issues/{number}")
        request.add_header("Accept", "application/vnd.github+json")
        if token:
            request.add_header("Authorization", f"Bearer {token}")
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                issue = json.load(response)
        except urllib.error.HTTPError as error:
            raise RuntimeError(f"cannot read issue #{number}: HTTP {error.code}") from None
        except urllib.error.URLError as error:
            raise RuntimeError(f"cannot read issue #{number}: {error.reason}") from None
        return [label["name"] for label in issue.get("labels", [])]

    return read


def pull_request(environment):
    """The pull request of the event of GitHub Actions, or `None` outside a pull request."""
    event_path = environment.get("GITHUB_EVENT_PATH")
    if not event_path:
        return None
    event = json.loads(pathlib.Path(event_path).read_text(encoding="utf-8"))
    return event.get("pull_request")


def collect(environment=None):
    environment = os.environ if environment is None else environment
    request = pull_request(environment)
    if request is None:
        return []
    return problems(request.get("body"), github_labels(environment))


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
