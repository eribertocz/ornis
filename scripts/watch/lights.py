"""The light of a row of the platform dependencies (DEP-2.1, DEP-2.2).

A row whose needed version is released is green. Otherwise a row whose `needed_by` is not known
is white. Otherwise, with a promised date: green when it is at least 2 days before `needed_by`,
yellow when it is less than 2 days before it or on it, red when it is after it. Without a
promised date: green when `needed_by` is 10 days away or more, red when it is less, a
`needed_by` already past included. "Days away" is `needed_by` minus the date of the day, in
whole days. No row is both yellow and red: a promise after `needed_by` is red (DEP-2.2).
"""

import datetime

GREEN = "green"
YELLOW = "yellow"
RED = "red"
WHITE = "white"
MARGIN_DAYS = 2
NOTICE_DAYS = 10
SYMBOLS = {GREEN: "🟢", YELLOW: "🟡", RED: "🔴", WHITE: "⚪"}


def date_of(text):
    """The date of a text `YYYY-MM-DD`."""
    return datetime.date.fromisoformat(text)


def days_away(needed_by, today):
    """`needed_by` minus the date of the day, in whole days; negative when already past."""
    return (date_of(needed_by) - today).days


def light(row, today):
    """The light of one row of `dependencies.json` on the date of the day."""
    promised = row["promised"]
    if promised["released"]:
        return GREEN
    if row["needed_by"] is None:
        return WHITE
    needed_by = row["needed_by"]["date"]
    if promised["date"] is not None:
        margin = (date_of(needed_by) - date_of(promised["date"])).days
        if margin >= MARGIN_DAYS:
            return GREEN
        return YELLOW if margin >= 0 else RED
    return GREEN if days_away(needed_by, today) >= NOTICE_DAYS else RED
