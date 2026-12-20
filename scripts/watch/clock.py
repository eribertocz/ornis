"""The clock of the watch workflow: the only place that reads the date of the day (ENG-1.7).

Every other function of the watch takes the date as an argument, so a test fixes it.
"""

import datetime


def today():
    """The date of the day, in UTC."""
    return datetime.datetime.now(datetime.timezone.utc).date()
