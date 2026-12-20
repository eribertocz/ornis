import pathlib
import re
import subprocess
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent.parent
MANIFEST = '[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2024"\npublish = false\n'


def invented_workspace(directory):
    """A workspace whose crate `invented-app` depends on the crate `invented-extra`."""
    root = pathlib.Path(directory)
    (root / "Cargo.toml").write_text('[workspace]\nresolver = "3"\nmembers = ["app", "extra"]\n', encoding="utf-8")
    for folder, name in (("app", "invented-app"), ("extra", "invented-extra")):
        (root / folder / "src").mkdir(parents=True)
        (root / folder / "src" / "lib.rs").write_text("", encoding="utf-8")
        (root / folder / "Cargo.toml").write_text(MANIFEST.format(name=name), encoding="utf-8")
    with (root / "app" / "Cargo.toml").open("a", encoding="utf-8") as manifest:
        manifest.write('\n[dependencies]\ninvented-extra = { path = "../extra" }\n')
    subprocess.run(["cargo", "generate-lockfile", "--offline", "--quiet"], cwd=root, check=True)
    return root


def bans_of(allowed):
    """The `[bans]` table of the real `deny.toml`, with the allow list replaced by `allowed`."""
    text = (ROOT / "deny.toml").read_text(encoding="utf-8")
    bans = text[text.index("[bans]") : text.index("[sources]")]
    listed = ", ".join(f'"{name}"' for name in allowed)
    return re.sub(r"allow = \[[^\]]*\]", f"allow = [{listed}]", bans)


def dependencies_check(root):
    """The bans part of the `dependencies` check, offline: `cargo deny check bans`."""
    completed = subprocess.run(
        ["cargo", "deny", "--offline", "--log-level", "error", "check", "bans"],
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return completed.returncode, completed.stderr


class DependenciesTest(unittest.TestCase):
    def test_eng_1_5_case_3_a_dependency_absent_from_deny_toml_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            root = invented_workspace(directory)
            (root / "deny.toml").write_text(bans_of(["invented-app"]), encoding="utf-8")
            status, output = dependencies_check(root)
            self.assertNotEqual(status, 0)
            self.assertIn("invented-extra", output)

    def test_eng_1_5_every_dependency_approved_passes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = invented_workspace(directory)
            (root / "deny.toml").write_text(bans_of(["invented-app", "invented-extra"]), encoding="utf-8")
            self.assertEqual(dependencies_check(root), (0, ""))

    def test_eng_1_5_the_licences_are_those_of_tec_4_1(self):
        text = (ROOT / "deny.toml").read_text(encoding="utf-8")
        licences = re.search(r"\[licenses\][^\[]*?allow = \[([^\]]*)\]", text, re.S).group(1)
        self.assertEqual(
            re.findall(r'"([^"]+)"', licences),
            [
                "MIT",
                "MIT-0",
                "Apache-2.0",
                "BSD-2-Clause",
                "BSD-3-Clause",
                "ISC",
                "Unicode-3.0",
                "Zlib",
            ],
        )


if __name__ == "__main__":
    unittest.main()
