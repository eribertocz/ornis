"""The runs of the shared runners in each repository of the platform (DEP-4.4).

For each repository of CMP-6, the number of runs whose status is `in_progress` and the number
whose status is `queued`, read from the public Actions interface, read only.
"""

OWNER = "eribertocz"
STATUSES = ("in_progress", "queued")


def counts(client, repositories):
    """`{repository: (running, waiting)}` of each repository."""
    found = {}
    for repository in repositories:
        numbers = []
        for status in STATUSES:
            answer = client.get(f"/repos/{OWNER}/{repository}/actions/runs?status={status}&per_page=1")
            numbers.append(answer["total_count"])
        found[repository] = tuple(numbers)
    return found
