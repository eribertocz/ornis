"""Check `unsafe` (ENG-1.2, TEC-3): `unsafe` only in the crates of TEC-3, each use with a
`// SAFETY:` comment above it.

Every crate root (`src/lib.rs`, `src/main.rs`) of a crate not listed in TEC-3 sets
`#![forbid(unsafe_code)]` and no file of it holds the keyword `unsafe` in code. A crate of TEC-3
sets `#![deny(unsafe_code)]` at its root, allows it in one place only, and every use of the
keyword has a `// SAFETY:` comment on the lines just above it (attributes may stand between).
Comments, strings and character literals are not code: the keyword inside them is ignored.
"""

import pathlib
import re
import sys
import tomllib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)

CHECK = "unsafe"
SYSTEM_CRATES = frozenset({"ornis-windows", "ornis-macos"})
KEYWORD = re.compile(r"\bunsafe\b")
FORBID = re.compile(r"#!\[forbid\(unsafe_code\)\]")
DENY = re.compile(r"#!\[deny\(unsafe_code\)\]")
ALLOW = re.compile(r"#!?\[(?:allow|expect)\(unsafe_code\)\]")
ROOTS = ("src/lib.rs", "src/main.rs")
RAW_STRING = re.compile(r'b?r(#*)"')
CHARACTER = re.compile(r"b?'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]{1,6}\}|.)|[^\\'\n])'")


def blank(text):
    """The text with every character but newlines replaced by spaces."""
    return "".join(character if character == "\n" else " " for character in text)


def block_comment_end(text, start):
    """The index just after the nested block comment that starts at `start`."""
    depth, index = 0, start
    while index < len(text):
        pair = text[index : index + 2]
        if pair == "/*":
            depth, index = depth + 1, index + 2
        elif pair == "*/":
            depth, index = depth - 1, index + 2
            if depth == 0:
                return index
        else:
            index += 1
    return len(text)


def string_end(text, start):
    """The index just after the string literal whose opening quote is at `start`."""
    index = start + 1
    while index < len(text) and text[index] != '"':
        index += 2 if text[index] == "\\" else 1
    return min(index + 1, len(text))


def is_identifier_character(character):
    """Whether a character can be part of a Rust identifier."""
    return character.isalnum() or character == "_"


def literal_end(text, index):
    """The end of a comment or literal starting at `index`, and whether its quotes are kept.

    `None` when no comment or literal starts there.
    """
    if text.startswith("//", index):
        end = text.find("\n", index)
        return (len(text) if end < 0 else end), False
    if text.startswith("/*", index):
        return block_comment_end(text, index), False
    if index > 0 and is_identifier_character(text[index - 1]):
        return None, False
    raw = RAW_STRING.match(text, index)
    if raw:
        closing = '"' + raw.group(1)
        end = text.find(closing, raw.end())
        return (len(text) if end < 0 else end + len(closing)), True
    if text.startswith('"', index) or text.startswith('b"', index):
        return string_end(text, text.index('"', index)), True
    character = CHARACTER.match(text, index)
    return (character.end(), True) if character else (None, False)


def mask(text):
    """Rust source with comments and the contents of string and character literals blanked.

    Line numbers are kept: every newline stays where it was. A literal keeps its quotes.
    """
    pieces, index, start = [], 0, 0
    while index < len(text):
        end, keep_quotes = literal_end(text, index) if text[index] in "/\"'rb" else (None, False)
        if end is None:
            index += 1
            continue
        pieces.append(text[start:index])
        literal = text[index:end]
        if keep_quotes:
            opening = literal.index(literal.lstrip("br#")[0]) + 1
            closing = len(literal) - len(literal.rstrip("#")) + 1
            pieces.append(literal[:opening] + blank(literal[opening:-closing]) + literal[-closing:])
        else:
            pieces.append(blank(literal))
        index = start = end
    pieces.append(text[start:])
    return "".join(pieces)


def line_of(text, offset):
    """The 1-based line of a character offset."""
    return text.count("\n", 0, offset) + 1


def has_safety_comment(lines, line_number):
    """Whether the comment lines just above `line_number` (1-based) hold `// SAFETY:`."""
    index = line_number - 2
    while index >= 0 and lines[index].strip().startswith("#["):
        index -= 1
    while index >= 0 and lines[index].strip().startswith("//"):
        if lines[index].strip().startswith("// SAFETY:"):
            return True
        index -= 1
    return False


def crate_of(path, crates):
    """The crate directory a file belongs to: the longest one that contains it."""
    owners = [directory for directory in crates if path.startswith(directory + "/")]
    return max(owners, key=len) if owners else None


def root_problems(path, code, system):
    """The problem of a crate root that does not set the attribute of its kind."""
    if system and not DENY.search(code):
        return [f"{path}: crate root without #![deny(unsafe_code)]"]
    if not system and not FORBID.search(code):
        return [f"{path}: crate root without #![forbid(unsafe_code)]"]
    return []


def file_problems(path, text, code, crate_name):
    """The problems of the uses of `unsafe` in one file."""
    lines = text.splitlines()
    problems = []
    for found in KEYWORD.finditer(code):
        line = line_of(code, found.start())
        if crate_name not in SYSTEM_CRATES:
            problems.append(f"{path}:{line}: unsafe in {crate_name}, a crate not listed in TEC-3")
        elif not has_safety_comment(lines, line):
            problems.append(f"{path}:{line}: unsafe without a // SAFETY: comment above it")
    return problems


def problems(files, crates):
    """The problems of the Rust files `{path: text}` of the crates `{directory: name}`."""
    found, allowances = [], {}
    for path in sorted(files):
        directory = crate_of(path, crates)
        if directory is None or not path.endswith(".rs"):
            continue
        name, code = crates[directory], mask(files[path])
        if path in (f"{directory}/{root}" for root in ROOTS):
            found.extend(root_problems(path, code, name in SYSTEM_CRATES))
        found.extend(file_problems(path, files[path], code, name))
        allowances[name] = allowances.get(name, 0) + len(ALLOW.findall(code))
    for name in sorted(allowances):
        if name in SYSTEM_CRATES and allowances[name] > 1:
            found.append(f"{name}: allow(unsafe_code) in {allowances[name]} places, not in one module")
    return found


def workspace_crates(paths, root):
    """The crate directories `{directory: package name}` among the tracked manifests."""
    crates = {}
    for path in paths:
        if path.endswith("Cargo.toml"):
            manifest = tomllib.loads((root / path).read_text(encoding="utf-8"))
            if "package" in manifest:
                crates[path.removesuffix("Cargo.toml").rstrip("/")] = manifest["package"]["name"]
    return crates


def tracked_files(root):
    """Every file git tracks or would track (untracked but not ignored), in byte order."""
    output = repository.git(["ls-files", "--cached", "--others", "--exclude-standard"], root)
    return sorted({line for line in output.splitlines() if line and (root / line).is_file()})


def collect(root=pathlib.Path(".")):
    paths = tracked_files(root)
    crates = workspace_crates(paths, root)
    files = {path: (root / path).read_text(encoding="utf-8") for path in paths if path.endswith(".rs")}
    return problems(files, crates)


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
