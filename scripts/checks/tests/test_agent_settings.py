import json
import pathlib
import unittest

import agent_settings


def rule(tool, command):
    return f"{tool}({command})" if command is not None else tool


def invented_settings(deny=None, allow=None):
    return {
        "permissions": {
            "allow": [rule(*entry) for entry in agent_settings.ALLOWED] if allow is None else allow,
            "deny": [rule(*entry) for entry in agent_settings.DENIED] if deny is None else deny,
        }
    }


class AgentSettingsTest(unittest.TestCase):
    def test_flu_5_2_settings_that_deny_and_allow_every_listed_command_pass(self):
        self.assertEqual(agent_settings.problems(invented_settings()), [])

    def test_flu_5_2_a_command_no_longer_denied_fails(self):
        deny = [rule(*entry) for entry in agent_settings.DENIED if entry != ("Bash", "git tag v1.0.0")]
        self.assertEqual(agent_settings.problems(invented_settings(deny=deny)), ["no longer denied: Bash(git tag v1.0.0)"])

    def test_flu_5_2_a_command_no_longer_allowed_fails(self):
        allow = [rule(*entry) for entry in agent_settings.ALLOWED if entry != ("Bash", "just check")]
        self.assertEqual(agent_settings.problems(invented_settings(allow=allow)), ["no longer allowed: Bash(just check)"])
        denied_too = invented_settings(deny=[rule(*entry) for entry in agent_settings.DENIED] + ["Bash(just *)"])
        self.assertIn("no longer allowed: Bash(just check)", agent_settings.problems(denied_too))

    def test_flu_5_2_a_shell_rule_does_not_match_a_tool_and_back(self):
        self.assertFalse(agent_settings.rule_matches("Bash(*merge*)", "mcp__github__merge_pull_request", None))
        self.assertFalse(agent_settings.rule_matches("*merge*", "Bash", "gh pr merge 1"))
        self.assertTrue(agent_settings.rule_matches("Bash(gh pr merge *)", "Bash", "gh pr merge 1"))
        self.assertFalse(agent_settings.rule_matches("Bash(gh pr merge *)", "Bash", "gh pr merged"))

    def test_flu_5_2_empty_settings_fail(self):
        expected = len(agent_settings.DENIED) + len(agent_settings.ALLOWED)
        self.assertEqual(len(agent_settings.problems({})), expected)
        self.assertEqual(len(agent_settings.problems(json.loads("[]"))), expected)
        self.assertTrue(pathlib.Path(agent_settings.SETTINGS_FILE).name == "settings.json")


if __name__ == "__main__":
    unittest.main()
