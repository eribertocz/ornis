"""The comparison of the compatibility table with the published advisories (CMP-5.2, CIN-3.2).

Usage: `python3 -I scripts/watch/advisories.py`

For every `current` and `superseded` row it reads the bills of materials of its modules, and asks the advisory database of
GitHub for the advisories of their components, and the repository of each module and of the bundled provider for its own
(DLV-13.1). It opens one issue for each new match. An issue has the identifier, the module and its version, and nothing
else that somebody published. An error stops it, so that a watch that sees nothing is never taken for one without news.
"""

import json
import pathlib
import re
import sys
import urllib.parse

DIRECTORY = pathlib.Path(__file__).resolve().parent
ROOT = DIRECTORY.parent.parent
sys.path.insert(0, str(DIRECTORY))
sys.path.insert(1, str(ROOT / "scripts" / "release"))
import github  # noqa: E402  (the directories of the scripts are added just above)
import published  # noqa: E402
import releases  # noqa: E402

TABLE = ROOT / "compatibility" / "table.json"
IDENTIFIER = re.compile(r"GHSA(?:-[0-9a-z]{4}){3}")
PROVIDER_NAME = re.compile(r"[a-z0-9][a-z0-9-]*")
SIGNER = re.compile(r"https://github\.com/([A-Za-z0-9-]+)/([A-Za-z0-9._-]+)/")
# The ecosystem of the database for each type of a package URL.
ECOSYSTEMS = {
    "cargo": "rust",
    "composer": "composer",
    "gem": "rubygems",
    "githubactions": "actions",
    "golang": "go",
    "hex": "erlang",
    "maven": "maven",
    "npm": "npm",
    "nuget": "nuget",
    "pub": "pub",
    "pypi": "pip",
    "swift": "swift",
}
# How many packages one request asks for, and the most answers that one page has.
PACKAGES = 50
PAGE = 100


def package(purl):
    """`(ecosystem, name, version)` of a package URL, or `None` for one that the database does not have."""
    kind, _, rest = purl.removeprefix("pkg:").partition("/")
    name, separator, version = rest.split("#")[0].split("?")[0].rpartition("@")
    if kind not in ECOSYSTEMS or not separator or not name:
        return None
    name, version = urllib.parse.unquote(name), urllib.parse.unquote(version)
    if kind == "maven":
        name = name.replace("/", ":")
    return ECOSYSTEMS[kind], name, version.removeprefix("v")


def packages(bill):
    """Every package of a bill of materials, those inside another component included."""
    found = set()
    left = list(bill.get("components", []))
    while left:
        component = left.pop()
        left.extend(component.get("components", []))
        named = package(component.get("purl", ""))
        if named:
            found.add(named)
    return found


def advisories_of(client, ecosystem, named):
    """The identifiers of the advisories that affect any `(name, version)` of `named`."""
    affects = ",".join(f"{name}@{version}" for name, version in named)
    query = f"ecosystem={ecosystem}&affects={github.quoted(affects)}&per_page={PAGE}"
    answer = client.get(f"/advisories?{query}")
    if len(answer) < PAGE:
        return {advisory["ghsa_id"] for advisory in answer}
    if len(named) == 1:
        raise ValueError("a package with more advisories than a page")
    middle = len(named) // 2
    return advisories_of(client, ecosystem, named[:middle]) | advisories_of(client, ecosystem, named[middle:])


def of_components(client, bills):
    """The identifiers of the advisories of every component of `bills`."""
    by_ecosystem = {}
    for ecosystem, name, version in sorted(set().union(*map(packages, bills))):
        by_ecosystem.setdefault(ecosystem, []).append((name, version))
    found = set()
    for ecosystem, named in by_ecosystem.items():
        for start in range(0, len(named), PACKAGES):
            found |= advisories_of(client, ecosystem, named[start : start + PACKAGES])
    return found


def order(version):
    """A key that orders versions as Semantic Versioning does; numbers that are missing are 0."""
    core, _, before = version.strip().removeprefix("v").split("+")[0].partition("-")
    numbers = [int(number) for number in core.split(".")]
    parts = [(0, int(part), "") if part.isdigit() else (1, 0, part) for part in before.split(".")] if before else []
    return numbers + [0] * (3 - len(numbers)), not before, parts


def is_affected(version, span):
    """Whether `version` is in the range `span`, such as `>= 0.5.0, < 0.6.1`. One that cannot be read affects it."""
    compare = {"<": lambda a, b: a < b, "<=": lambda a, b: a <= b, ">": lambda a, b: a > b, ">=": lambda a, b: a >= b, "=": lambda a, b: a == b}
    try:
        for part in filter(None, (part.strip() for part in (span or "").split(","))):
            sign, limit = re.fullmatch(r"([<>]=?|=)?\s*(\S+)", part).groups()
            if not compare[sign or "="](order(version), order(limit)):
                return False
    except (AttributeError, ValueError):
        return True
    return True


def of_repository(client, owner, repository, version):
    """The identifiers of the advisories that a repository published about this version of its own."""
    answer = client.get(f"/repos/{owner}/{repository}/security-advisories?state=published&per_page={PAGE}")
    if len(answer) >= PAGE:
        raise ValueError(f"more advisories of {repository} than a page")
    found = set()
    for advisory in answer:
        spans = [entry.get("vulnerable_version_range") for entry in advisory.get("vulnerabilities") or []]
        if not spans or any(is_affected(version, span) for span in spans):
            found.add(advisory["ghsa_id"])
    return found


def providers(table):
    """The `(name, version, owner, repository)` of the bundled provider of every row that is not withdrawn, each once."""
    found = {}
    for row in table["rows"]:
        provider = row["bundled_provider"]
        if row["status"] != published.WITHDRAWN and provider is not None:
            signer = SIGNER.match(provider["signer"])
            if not (signer and PROVIDER_NAME.fullmatch(provider["name"]) and published.VERSION.fullmatch(provider["version"])):
                raise published.Unexpected("the bundled provider of the table")
            found[(provider["name"], provider["version"], *signer.groups())] = None
    return list(found)


def matches(client, table, get):
    """The title of the issue of each advisory of the rows, each once."""
    found = {}
    for module, version, digest in published.releases_of(table):
        own = of_repository(client, published.OWNER, module, version)
        found.setdefault((module, version), set()).update(own | of_components(client, published.bills(module, version, digest, get)))
    for name, version, owner, repository in providers(table):
        found.setdefault((name, version), set()).update(of_repository(client, owner, repository, version))
    titles = []
    for (name, version), identifiers in found.items():
        for identifier in sorted(identifiers):
            if not IDENTIFIER.fullmatch(identifier):
                raise published.Unexpected("the identifier of an advisory")
            titles.append(f"Advisory: {identifier} in {name} {version}")
    return titles


def open_new(client, table, get=published.download):
    """Open an issue for each match without one, open or closed; returns the titles opened."""
    titles = matches(client, table, get)
    known = releases.existing_titles(client) if titles else set()
    opened = [title for title in titles if title not in known]
    for title in opened:
        client.request("POST", f"/repos/{releases.OWNER}/{releases.REPOSITORY}/issues", {"title": title})
    return opened


def main():
    """Compare the table of this commit with the advisories of today."""
    for title in open_new(github.Client(), json.loads(TABLE.read_text(encoding="utf-8"))):
        print(f"opened {title}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
