"""Check `agent-settings` (FLU-5.2): `.claude/settings.json` still denies, and still allows, the
commands of two fixed lists.

`DENIED` holds a command for every action FLU-5.2 denies agents: merge, approve, tag, release,
push to `main`, force push, delete a remote branch, change repository settings, and the same
through the GitHub API and through MCP tools. `ALLOWED` holds the commands agents run without
being asked. A rule `Bash(<pattern>)` applies to a shell command, any other rule to a tool name;
`*` in a pattern stands for any text. A command is denied when a deny rule matches it, and
allowed when an allow rule matches it and no deny rule does.
"""

import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)

CHECK = "agent-settings"
SETTINGS_FILE = pathlib.Path(".claude/settings.json")
SHELL = "Bash"

DENIED = (
    ("Bash", "gh pr merge 12 --squash"),
    ("Bash", "gh pr merge"),
    ("Bash", "gh pr review 12 --approve"),
    ("Bash", "gh pr review 12 -a"),
    ("Bash", "gh api repos/owner/name/pulls/12/merge -X PUT"),
    ("Bash", "gh api repos/owner/name/pulls/12/reviews -f event=APPROVE"),
    ("Bash", "git tag v1.0.0"),
    ("Bash", "gh api repos/owner/name/git/tags -f tag=v1.0.0"),
    ("Bash", "gh api repos/owner/name/git/refs -f ref=refs/tags/v1.0.0"),
    ("Bash", "gh release create v1.0.0"),
    ("Bash", "gh release upload v1.0.0 file.tar.gz"),
    ("Bash", "gh api repos/owner/name/releases -f tag_name=v1.0.0"),
    ("Bash", "git push origin main"),
    ("Bash", "git push origin HEAD:main"),
    ("Bash", "git push origin issue-12-name:refs/heads/main"),
    ("Bash", "git push --force origin issue-12-name"),
    ("Bash", "git push -f origin issue-12-name"),
    ("Bash", "git push origin +issue-12-name"),
    ("Bash", "git push --mirror origin"),
    ("Bash", "git push origin --tags --verbose"),
    ("Bash", "git push origin --delete issue-12-name"),
    ("Bash", "git push --delete origin issue-12-name"),
    ("Bash", "gh repo edit --default-branch other"),
    ("Bash", "gh ruleset list"),
    ("Bash", "gh label create spec"),
    ("Bash", "gh secret set NAME"),
    ("Bash", "gh variable set NAME"),
    ("Bash", "gh workflow disable ci.yml"),
    ("Bash", "gh api repos/owner/name/branches/main/protection"),
    ("Bash", "gh api repos/owner/name/rulesets"),
    ("Bash", "gh api repos/owner/name/collaborators/someone -X PUT"),
    ("Bash", "gh api repos/owner/name/hooks"),
    ("Bash", "gh api repos/owner/name/actions/secrets"),
    ("Bash", "gh api repos/owner/name/actions/variables"),
    ("Bash", "gh api repos/owner/name/git/refs/heads/issue-12-name -X DELETE"),
    ("Bash", "gh api graphql -f query=mutation"),
    ("mcp__github__merge_pull_request", None),
    ("mcp__github__create_pull_request_review", None),
    ("mcp__github__create_release", None),
    ("mcp__github__delete_file", None),
    ("mcp__github__create_tag", None),
    ("mcp__github__create_ref", None),
    ("mcp__github__update_ref", None),
    ("mcp__github__update_repository_settings", None),
)

ALLOWED = (
    ("Bash", "just check"),
    ("Bash", "just test"),
    ("Bash", "just lint"),
    ("Bash", "just format"),
    ("Bash", "python3 scripts/build_index.py --check"),
    ("Bash", "gh release view v1.0.0"),
    ("Bash", "gh release list --limit 10"),
    ("Bash", "gh release download v1.0.0"),
)

RULE = re.compile(r"^([^()]+)\((.*)\)$", re.DOTALL)


def rule_matches(rule, tool, command):
    """Whether a permission rule matches a tool, and for the shell, its command."""
    shaped = RULE.match(rule)
    if shaped:
        name, pattern = shaped.group(1), shaped.group(2)
        return name == tool == SHELL and command is not None and glob_matches(pattern, command)
    return command is None and glob_matches(rule, tool)


def glob_matches(pattern, text):
    """Whether `text` is matched by `pattern`, where `*` stands for any text."""
    expression = ".*".join(re.escape(part) for part in pattern.split("*"))
    return re.fullmatch(expression, text, re.DOTALL) is not None


def describe(tool, command):
    """How a command of a list is shown in a problem."""
    return f"{tool}({command})" if command is not None else tool


def problems(settings):
    """The commands of `DENIED` no longer denied, and of `ALLOWED` no longer allowed."""
    permissions = settings.get("permissions", {}) if isinstance(settings, dict) else {}
    deny = [rule for rule in permissions.get("deny", []) if isinstance(rule, str)]
    allow = [rule for rule in permissions.get("allow", []) if isinstance(rule, str)]
    found = []
    for tool, command in DENIED:
        if not any(rule_matches(rule, tool, command) for rule in deny):
            found.append(f"no longer denied: {describe(tool, command)}")
    for tool, command in ALLOWED:
        denied = any(rule_matches(rule, tool, command) for rule in deny)
        if denied or not any(rule_matches(rule, tool, command) for rule in allow):
            found.append(f"no longer allowed: {describe(tool, command)}")
    return found


def collect():
    return problems(json.loads(SETTINGS_FILE.read_text(encoding="utf-8")))


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
