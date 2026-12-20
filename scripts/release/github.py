"""A small client of the GitHub REST interface for the workflows of this repository.

It reads the token from `GITHUB_TOKEN` and sends it only to `https://api.github.com`. A test
gives it another `opener` and reads no network.
"""

import json
import os
import urllib.parse
import urllib.request

API = "https://api.github.com"
PAGE_SIZE = 100
MAXIMUM_PAGES = 100


class Client:
    """Requests to the GitHub REST interface, with the token of the workflow."""

    def __init__(self, token=None, opener=urllib.request.urlopen):
        self.token = os.environ.get("GITHUB_TOKEN", "") if token is None else token
        self.opener = opener

    def request(self, method, path, body=None):
        """The JSON answer to one request; an HTTP error raises."""
        headers = {"Accept": "application/vnd.github+json", "X-GitHub-Api-Version": "2022-11-28"}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        data = None
        if body is not None:
            data = json.dumps(body).encode("utf-8")
            headers["Content-Type"] = "application/json"
        request = urllib.request.Request(API + path, data=data, headers=headers, method=method)
        with self.opener(request, timeout=60) as response:
            content = response.read()
        return json.loads(content) if content else None

    def get(self, path):
        """The JSON answer to a `GET`."""
        return self.request("GET", path)

    def pages(self, path, key=None):
        """Every item of a paged list, page after page of 100 until a page is not full.

        `key` names the list inside the answer when the answer is an object.
        """
        items = []
        separator = "&" if "?" in path else "?"
        for page in range(1, MAXIMUM_PAGES + 1):
            answer = self.get(f"{path}{separator}per_page={PAGE_SIZE}&page={page}")
            found = answer[key] if key else answer
            items.extend(found)
            if len(found) < PAGE_SIZE:
                return items
        raise ValueError(f"more than {MAXIMUM_PAGES} pages at {path}")


def quoted(text):
    """A text as one segment of a path or a query."""
    return urllib.parse.quote(text, safe="")
