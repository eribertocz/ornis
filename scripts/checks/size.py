"""Check `size` (ENG-1.3): a function has at most 50 lines and a code file at most 400, tests
not counted; no file exceeds 600 lines.

Code files are the Rust (`.rs`), Python (`.py`) and Go (`.go`) files of the repository (TEC-5.2).
Tests are not counted: files under a `tests/` directory, Python files named `test_*.py`, Go files
named `*_test.go`, and in Rust the items marked `#[cfg(test)]` or `#[test]`. A function counts
from the line of its signature to the line of its end; Python decorators and Rust attributes are
not counted. A Go function is a top-level `func`, formatted by `gofmt`: it ends at the first line
that is only `}`, comments and literals not counted. The 600-line limit
counts every line of every code file, tests included, and no exception lifts it.

`size-exceptions.toml`, when it exists, holds the exceptions the maintainer approved:
`[[file]]` tables with `path` and `lines`, and `[[function]]` tables with `path`, `name` and
`lines`; each raises the limit of that one file or function to `lines`.
"""

import ast
import dataclasses
import pathlib
import re
import sys
import tomllib

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import repository  # noqa: E402  (the directory of the checks is added just above)
import unsafe  # noqa: E402

CHECK = "size"
FUNCTION_LINES = 50
FILE_LINES = 400
ABSOLUTE_LINES = 600
EXCEPTIONS_FILE = pathlib.Path("size-exceptions.toml")
RUST_FUNCTION = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
RUST_TEST_ATTRIBUTE = re.compile(r"#\[(?:cfg\(test\)|(?:[A-Za-z_]+::)?test)\]")
GO_FUNCTION = re.compile(r"^func\s+(?:\([^)]*\)\s*)?([A-Za-z_][A-Za-z0-9_]*)")
GO_LITERAL = re.compile(r'//[^\n]*|/\*.*?\*/|`[^`]*`|"(?:\\.|[^"\\\n])*"|\'(?:\\.|[^\'\\\n])*\'', re.S)


@dataclasses.dataclass(frozen=True)
class Exceptions:
    """The approved limits: `{path: lines}` for files, `{(path, name): lines}` for functions."""

    files: dict = dataclasses.field(default_factory=dict)
    functions: dict = dataclasses.field(default_factory=dict)


def parse_exceptions(text):
    """The exceptions of a `size-exceptions.toml` text."""
    document = tomllib.loads(text)
    files = {entry["path"]: entry["lines"] for entry in document.get("file", [])}
    functions = {(entry["path"], entry["name"]): entry["lines"] for entry in document.get("function", [])}
    return Exceptions(files, functions)


def is_test_path(path):
    """Whether a whole file is a test."""
    parts = pathlib.PurePosixPath(path).parts
    return "tests" in parts[:-1] or parts[-1].startswith("test_") or parts[-1].endswith("_test.go")


def item_end(code, start):
    """The offset just after the item that starts at `start`: its `;` or its closing brace.

    `None` for an item without body, which ends at `;` before any `{`.
    """
    index = start
    while index < len(code) and code[index] not in "{;":
        index += 1
    if index >= len(code) or code[index] == ";":
        return None
    depth = 0
    for position in range(index, len(code)):
        if code[position] == "{":
            depth += 1
        elif code[position] == "}":
            depth -= 1
            if depth == 0:
                return position + 1
    return len(code)


def rust_test_lines(code):
    """The set of 1-based lines inside items marked as tests."""
    lines = set()
    for found in RUST_TEST_ATTRIBUTE.finditer(code):
        end = item_end(code, found.end())
        if end is not None:
            lines.update(range(unsafe.line_of(code, found.start()), unsafe.line_of(code, end - 1) + 1))
    return lines


def rust_measures(text):
    """The counted lines of a Rust file and its functions `(name, first line, lines)`."""
    code = unsafe.mask(text)
    tests = rust_test_lines(code)
    functions = []
    for found in RUST_FUNCTION.finditer(code):
        first = unsafe.line_of(code, found.start())
        end = item_end(code, found.end())
        if end is not None and first not in tests:
            functions.append((found.group(1), first, unsafe.line_of(code, end - 1) - first + 1))
    counted = len([number for number in range(1, len(text.splitlines()) + 1) if number not in tests])
    return counted, functions


def python_measures(text):
    """The counted lines of a Python file and its functions `(name, first line, lines)`."""
    functions = [
        (node.name, node.lineno, node.end_lineno - node.lineno + 1)
        for node in ast.walk(ast.parse(text))
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
    ]
    return len(text.splitlines()), sorted(functions, key=lambda function: function[1])


def go_mask(text):
    """Go source with comments and the contents of string and rune literals blanked; every
    newline stays where it was."""
    return GO_LITERAL.sub(lambda found: unsafe.blank(found.group(0)), text)


def go_measures(text):
    """The counted lines of a Go file and its top-level functions `(name, first line, lines)`."""
    lines = go_mask(text).splitlines()
    functions = []
    for index, line in enumerate(lines):
        found = GO_FUNCTION.match(line)
        if not found:
            continue
        if line.rstrip().endswith("}"):
            functions.append((found.group(1), index + 1, 1))
            continue
        end = next((later for later in range(index + 1, len(lines)) if lines[later].rstrip() == "}"), None)
        if end is not None:
            functions.append((found.group(1), index + 1, end - index + 1))
    return len(text.splitlines()), functions


MEASURES = {".rs": rust_measures, ".py": python_measures, ".go": go_measures}


def file_problems(path, text, exceptions):
    """The size problems of one code file."""
    total = len(text.splitlines())
    if total > ABSOLUTE_LINES:
        return [f"{path}: {total} lines in all, more than {ABSOLUTE_LINES}"]
    if is_test_path(path):
        return []
    counted, functions = MEASURES[pathlib.PurePosixPath(path).suffix](text)
    problems = []
    file_limit = exceptions.files.get(path, FILE_LINES)
    if counted > file_limit:
        problems.append(f"{path}: {counted} lines, more than {file_limit}")
    for name, first, lines in functions:
        limit = exceptions.functions.get((path, name), FUNCTION_LINES)
        if lines > limit:
            problems.append(f"{path}:{first}: function {name} has {lines} lines, more than {limit}")
    return problems


def problems(files, exceptions):
    """The size problems of the files `{path: text}`; files that are not code are ignored."""
    found = []
    for path in sorted(files):
        if pathlib.PurePosixPath(path).suffix in MEASURES:
            found.extend(file_problems(path, files[path], exceptions))
    return found


def collect(root=pathlib.Path(".")):
    exceptions_path = root / EXCEPTIONS_FILE
    exceptions = parse_exceptions(exceptions_path.read_text(encoding="utf-8")) if exceptions_path.exists() else Exceptions()
    paths = [path for path in unsafe.tracked_files(root) if pathlib.PurePosixPath(path).suffix in MEASURES]
    return problems({path: (root / path).read_text(encoding="utf-8") for path in paths}, exceptions)


def main():
    return repository.run(CHECK, collect)


if __name__ == "__main__":
    sys.exit(main())
