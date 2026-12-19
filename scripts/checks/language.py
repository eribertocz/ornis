"""Check `language` (FLU-10.1): no text outside English in committed files and commit messages.

A text fails when it holds a word of `language-words.txt`, a list of common words of Spanish,
Portuguese, French, Italian and German, as a whole word in any letter case. Every file git
tracks is read, except files that are not UTF-8 text and the word list itself. The commit
messages read are those of the branch against its base (none on `main`).

Quoted product texts are excluded by two patterns:
- in a Markdown file under `spec/`, the text between straight double quotes on one line,
  `"…"` (the pattern `QUOTED` below), where the specification quotes the Spanish text a person
  reads;
- every file under a directory named `catalog/` or `catalogs/` at any depth (the pattern
  `CATALOG` below), where the text catalogs of ENG-1.9 live.
"""

import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import branch  # noqa: E402  (the directory of the checks is added just above)
import repository  # noqa: E402

CHECK = "language"
WORDS_FILE = pathlib.Path(__file__).resolve().parent / "language-words.txt"
WORDS_PATH = "scripts/checks/language-words.txt"
QUOTED = re.compile(r'"[^"\n]*"')
CATALOG = re.compile(r"(?:^|/)catalogs?/")


def load_words(text):
    """The words of a word list file."""
    return [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("#")]


def word_pattern(words):
    """A pattern that finds any of the words as a whole word, in any letter case."""
    alternatives = "|".join(re.escape(word) for word in sorted(words, key=len, reverse=True))
    return re.compile(rf"(?<!\w)(?:{alternatives})(?!\w)", re.IGNORECASE)


def excluded(path):
    """Whether a repository path is not read at all."""
    return path == WORDS_PATH or bool(CATALOG.search(path))


def readable_text(path, text):
    """The text of a file that is checked: quoted texts removed from the specification."""
    if path.startswith("spec/") and path.endswith(".md"):
        return QUOTED.sub('""', text)
    return text


def text_problems(source, text, pattern):
    """One problem per line of a text that holds a word of another language."""
    found = []
    for number, line in enumerate(text.splitlines(), start=1):
        match = pattern.search(line)
        if match:
            found.append(f"{source}:{number}: {match.group(0)}")
    return found


def file_problems(files, pattern):
    """The problems of (path, text) pairs of committed files."""
    found = []
    for path, text in files:
        if not excluded(path):
            found += text_problems(path, readable_text(path, text), pattern)
    return found


def message_problems(commits, pattern):
    """The problems of (hash, message) pairs of commits."""
    found = []
    for commit, message in commits:
        found += text_problems(f"commit {commit[:12]}", message, pattern)
    return found


def committed_files():
    """Every tracked file that is UTF-8 text, as (path, text), in path order."""
    files = []
    for path in sorted(repository.git(["ls-files", "-z"]).split("\x00")):
        if not path or excluded(path):
            continue
        try:
            files.append((path, pathlib.Path(path).read_text(encoding="utf-8")))
        except (UnicodeDecodeError, FileNotFoundError, IsADirectoryError):
            continue
    return files


def collect():
    pattern = word_pattern(load_words(WORDS_FILE.read_text(encoding="utf-8")))
    commits = [] if branch.kind(repository.branch_name()) == "main" else repository.commit_messages()
    return file_problems(committed_files(), pattern) + message_problems(commits, pattern)


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
