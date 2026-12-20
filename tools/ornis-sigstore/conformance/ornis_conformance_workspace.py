"""Leave the workspace of a sigstore-conformance case before the suite removes it.

The suite's `workspace` fixture changes into a temporary directory and removes it at teardown
while it is still the working directory, which Windows refuses. Loaded with `-p` only by
`.github/workflows/sigstore-conformance.yml`, this plugin returns to the directory the run
started in before the fixtures of each case are torn down. It changes no case and no result.
"""

import os

import pytest

_START_DIRECTORY = os.getcwd()


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_teardown(item, nextitem):
    """Return to the starting directory, then let the suite tear the case down."""
    os.chdir(_START_DIRECTORY)
    yield
