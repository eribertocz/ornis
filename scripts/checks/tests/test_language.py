import pathlib
import unittest

import language

WORDS = language.load_words(language.WORDS_FILE.read_text(encoding="utf-8"))
PATTERN = language.word_pattern(WORDS)
FOREIGN = WORDS[0]


class LanguageTest(unittest.TestCase):
    def test_flu_10_1_english_files_and_messages_pass(self):
        files = [("README.md", "The integrator installs the modules.\nPassword, user, folder.\n")]
        commits = [("c" * 40, "feat(check): verify the release sheet (#12)")]
        self.assertEqual(language.file_problems(files, PATTERN), [])
        self.assertEqual(language.message_problems(commits, PATTERN), [])

    def test_flu_10_1_another_language_in_a_file_fails(self):
        files = [("docs/guide.md", f"First line.\nSecond line with {FOREIGN.upper()} inside.\n")]
        self.assertEqual(language.file_problems(files, PATTERN), [f"docs/guide.md:2: {FOREIGN.upper()}"])

    def test_flu_10_1_another_language_in_a_commit_message_fails(self):
        commits = [("d" * 40, f"feat: {FOREIGN} (#7)")]
        self.assertEqual(language.message_problems(commits, PATTERN), [f"commit dddddddddddd:1: {FOREIGN}"])

    def test_flu_10_1_every_language_of_the_list_is_found(self):
        for word in WORDS:
            self.assertEqual(len(language.text_problems("x", f"A {word}.", PATTERN)), 1, word)

    def test_flu_10_1_quoted_spanish_in_the_specification_and_catalogs_are_excluded(self):
        quoted = f'The text is: "{FOREIGN} {FOREIGN}".\n'
        files = [("spec/behavior/installer.md", quoted), ("console/catalogs/es.json", f"{FOREIGN}\n")]
        self.assertEqual(language.file_problems(files, PATTERN), [])
        self.assertEqual(len(language.file_problems([("docs/installer.md", quoted)], PATTERN)), 1)
        self.assertEqual(len(language.file_problems([("spec/notes.txt", quoted)], PATTERN)), 1)

    def test_flu_10_1_the_word_list_is_not_read(self):
        self.assertTrue(language.excluded(language.WORDS_PATH))
        self.assertTrue(pathlib.Path(language.WORDS_PATH).name == language.WORDS_FILE.name)


if __name__ == "__main__":
    unittest.main()
