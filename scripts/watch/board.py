"""The description of the issue `Platform dependencies`, the board of DEP-3.1.

It keeps the fixed shape of the board: the date of the update, the lights, the timeline of the
versions (DEP-1.6), the versions of each module with the days left, one table per module that
must act with the light of each row (DEP-2), and last the runs of the shared runners (DEP-4.4).
"""

import datetime
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import lights  # noqa: E402  (the directory of the watch scripts is added just above)

MODULES = ("ornis", "mergus", "menura", "accipiter", "ceyx", "nucifraga")
SOURCE = "https://github.com/eribertocz/ornis/blob/main/spec/platform/dependencies.json"
VERSION_DAYS = 5
SUMMARY_VERSIONS = 2
LEGEND = (
    "Lights (DEP-2): 🟢 released or promised with 2 days of margin · 🟡 less than 2 days of margin · "
    "🔴 late, or no date while needed within 10 days · ⚪ not dated yet."
)
ROW_HEADING = "| | Row | Who waits | Needs | Needed by | Promised | Source |\n|---|---|---|---|---|---|---|\n"
RUNS_HEADING = "## Runs of the shared runners (DEP-4.4)\n\n| Repository | Running | Waiting |\n|---|---|---|\n"


def header(today):
    """The date of the update and the lights."""
    return (
        f"Updated {today.isoformat()} from [`spec/platform/dependencies.json`]({SOURCE}) (DEP-3.1). "
        "Do not write here: comment on your request issue instead.\n\n" + LEGEND + "\n\n\n"
    )


def timeline(plans):
    """The timeline: each dated version as its five days, ending on its date (DEP-1.6, RDM-4.5)."""
    lines = [
        "## Timeline of the versions (DEP-1.6)\n\n",
        "Each bar is a version: its five days (RDM-4.5), ending on its target date.\n\n",
        "```mermaid\ngantt\n    dateFormat YYYY-MM-DD\n    axisFormat %d %b\n    todayMarker on\n",
    ]
    for plan in plans:
        dated = [version for version in plan["versions"] if version["date"]]
        if dated:
            lines.append(f"    section {plan['module']}\n")
        for version in dated:
            end = lights.date_of(version["date"])
            start = end - datetime.timedelta(days=VERSION_DAYS - 1)
            lines.append(f"    {version['version']} : {start.isoformat()}, {end.isoformat()}\n")
    lines.append("```\n\n")
    return "".join(lines)


def summary(plan):
    """The summary line of the versions of one module: its first two versions and their dates."""
    shown = [f"{version['version']} {version['date'] or 'no date'}" for version in plan["versions"][:SUMMARY_VERSIONS]]
    more = " …" if len(plan["versions"]) > SUMMARY_VERSIONS else ""
    return f"<b>{plan['module']}</b>: {', '.join(shown)}{more}"


def versions(plans, today):
    """The versions of each module, with the days left to each date (DEP-1.6)."""
    parts = ["## Versions of each module\n\n"]
    for plan in plans:
        parts.append(f"<details><summary>{summary(plan)}</summary>\n\n")
        parts.append("| Version | Date | Days left | Theme |\n|---|---|---|---|\n")
        for version in plan["versions"]:
            date = version["date"]
            left = str(lights.days_away(date, today)) if date else "—"
            parts.append(f"| {version['version']} | {date or 'no date'} | {left} | {version.get('theme', '')} |\n")
        parts.append(f"\nSource: [link]({plan['source']})\n\n</details>\n\n")
    return "".join(parts) + "\n"


def promised_text(promised):
    """What the needed module promised: `released V on D`, `V on D`, or what is missing."""
    version = promised["version"] or "no version"
    date = f"on {promised['date']}" if promised["date"] else "no date"
    if promised["released"]:
        return f"released {version} {date}"
    separator = " " if promised["date"] else ", "
    return f"{version}{separator}{date}"


def row_line(row, today):
    """One row of a table of needs, with its light."""
    symbol = lights.SYMBOLS[lights.light(row, today)]
    needer = f"`{row['needer']['module']}` {row['needer']['version']}"
    needs = f"{row['needs'].get('version') or 'a release'}: {row['needs']['what']}"
    needed_by = row["needed_by"]["date"] if row["needed_by"] else "—"
    return f"| {symbol} | {row['id']} | {needer} | {needs} | {needed_by} | {promised_text(row['promised'])} | [link]({row['source']}) |\n"


def row_number(row):
    """The number of a row identifier `DEP-<n>`, to sort rows in their order."""
    return int(row["id"].removeprefix("DEP-"))


def needs(rows, today):
    """One table per module that must act: the rows where it is the needed module (DEP-3.1)."""
    parts = []
    for module in MODULES:
        group = sorted((row for row in rows if row["needs"]["module"] == module), key=row_number)
        if group:
            parts.append(f"## What others need from `{module}`\n\n" + ROW_HEADING)
            parts.extend(row_line(row, today) for row in group)
            parts.append("\n")
    return "".join(parts)


def runs_section(counts):
    """The runs running and waiting in each repository of CMP-6, in its order (DEP-4.4)."""
    lines = [RUNS_HEADING]
    lines.extend(f"| `{module}` | {counts[module][0]} | {counts[module][1]} |\n" for module in MODULES)
    return "".join(lines)


def board(table, today, counts):
    """The whole description of the board for the table, the date of the day and the run counts.

    `counts` maps each repository of CMP-6 to `(running, waiting)`.
    """
    plans = table.get("versions", [])
    return header(today) + timeline(plans) + versions(plans, today) + needs(table["rows"], today) + runs_section(counts)
