import unittest

import size


def rust_function(name, lines):
    """An invented Rust function of exactly `lines` lines, signature and closing brace included."""
    body = [f"    let value_{index} = {index};" for index in range(lines - 2)]
    return "\n".join([f"fn {name}() {{", *body, "}"]) + "\n"


def python_function(name, lines):
    """An invented Python function of exactly `lines` lines."""
    body = [f"    value_{index} = {index}" for index in range(lines - 1)]
    return "\n".join([f"def {name}():", *body]) + "\n"


def go_function(name, lines):
    """An invented Go function of exactly `lines` lines, signature and closing brace included."""
    body = [f"\tvalue{index} := {index}" for index in range(lines - 2)]
    return "\n".join([f"func {name}() {{", *body, "}"]) + "\n"


def lines_of_code(count):
    return "".join(f"const VALUE_{index}: u8 = 0;\n" for index in range(count))


class SizeTest(unittest.TestCase):
    def test_eng_1_3_case_1_a_function_of_51_lines_fails(self):
        files = {"crates/a/src/lib.rs": rust_function("long_function", 51)}
        self.assertEqual(
            size.problems(files, size.Exceptions()),
            ["crates/a/src/lib.rs:1: function long_function has 51 lines, more than 50"],
        )

    def test_eng_1_3_a_function_of_50_lines_passes(self):
        files = {"crates/a/src/lib.rs": rust_function("short_function", 50)}
        self.assertEqual(size.problems(files, size.Exceptions()), [])

    def test_eng_1_3_a_python_function_of_51_lines_fails(self):
        files = {"scripts/checks/invented.py": "import os\n\n" + python_function("long_function", 51)}
        self.assertEqual(
            size.problems(files, size.Exceptions()),
            ["scripts/checks/invented.py:3: function long_function has 51 lines, more than 50"],
        )

    def test_eng_1_3_braces_in_strings_and_comments_do_not_end_a_function(self):
        text = 'fn tricky() {\n    let text = "}";\n    // }\n    let letter = \'}\';\n' + "    let x = 1;\n" * 46 + "}\n"
        self.assertEqual(
            size.problems({"crates/a/src/lib.rs": text}, size.Exceptions()),
            ["crates/a/src/lib.rs:1: function tricky has 51 lines, more than 50"],
        )

    def test_eng_1_3_a_declaration_without_body_is_not_a_function_body(self):
        text = "trait Invented {\n    fn declared(&self);\n}\n" + rust_function("short_function", 10)
        self.assertEqual(size.problems({"crates/a/src/lib.rs": text}, size.Exceptions()), [])

    def test_eng_1_3_a_file_of_401_lines_fails_and_of_400_passes(self):
        self.assertEqual(
            size.problems({"crates/a/src/lib.rs": lines_of_code(401)}, size.Exceptions()),
            ["crates/a/src/lib.rs: 401 lines, more than 400"],
        )
        self.assertEqual(size.problems({"crates/a/src/lib.rs": lines_of_code(400)}, size.Exceptions()), [])

    def test_eng_1_3_tests_are_not_counted(self):
        tests = "#[cfg(test)]\nmod tests {\n" + rust_function("long_test", 80) + "}\n"
        text = lines_of_code(390) + "#[test]\n" + rust_function("other_long_test", 60) + tests
        self.assertEqual(size.problems({"crates/a/src/lib.rs": text}, size.Exceptions()), [])
        self.assertEqual(size.problems({"crates/a/tests/invented.rs": rust_function("long_test", 80)}, size.Exceptions()), [])
        self.assertEqual(size.problems({"scripts/checks/tests/test_x.py": python_function("test_x", 80)}, size.Exceptions()), [])

    def test_eng_1_3_no_file_exceeds_600_lines_tests_included(self):
        text = lines_of_code(10) + "#[cfg(test)]\nmod tests {\n" + lines_of_code(600) + "}\n"
        self.assertEqual(
            size.problems({"crates/a/src/lib.rs": text}, size.Exceptions()),
            ["crates/a/src/lib.rs: 613 lines in all, more than 600"],
        )

    def test_eng_1_3_an_exception_raises_the_limit_of_one_file_or_function(self):
        exceptions = size.parse_exceptions(
            '[[file]]\npath = "crates/a/src/lib.rs"\nlines = 450\n\n'
            '[[function]]\npath = "crates/a/src/lib.rs"\nname = "long_function"\nlines = 60\n'
        )
        text = lines_of_code(390) + rust_function("long_function", 55)
        self.assertEqual(size.problems({"crates/a/src/lib.rs": text}, exceptions), [])
        self.assertEqual(
            size.problems({"crates/b/src/lib.rs": text}, exceptions),
            [
                "crates/b/src/lib.rs: 445 lines, more than 400",
                "crates/b/src/lib.rs:391: function long_function has 55 lines, more than 50",
            ],
        )

    def test_eng_1_3_an_exception_never_allows_more_than_600_lines(self):
        exceptions = size.parse_exceptions('[[file]]\npath = "crates/a/src/lib.rs"\nlines = 900\n')
        self.assertEqual(
            size.problems({"crates/a/src/lib.rs": lines_of_code(601)}, exceptions),
            ["crates/a/src/lib.rs: 601 lines in all, more than 600"],
        )

    def test_eng_1_3_a_go_function_of_51_lines_fails_and_of_50_passes(self):
        text = "package invented\n\n" + go_function("longFunction", 51) + go_function("shortFunction", 50)
        self.assertEqual(
            size.problems({"tools/invented/main.go": text}, size.Exceptions()),
            ["tools/invented/main.go:3: function longFunction has 51 lines, more than 50"],
        )

    def test_eng_1_3_a_go_method_and_a_one_line_function_are_measured(self):
        method = "func (value *invented) method() {\n" + "\tx := 1\n" * 49 + "}\n"
        text = "package invented\n\nfunc short() { return }\n\n" + method
        self.assertEqual(
            size.problems({"tools/invented/main.go": text}, size.Exceptions()),
            ["tools/invented/main.go:5: function method has 51 lines, more than 50"],
        )

    def test_eng_1_3_braces_in_go_strings_and_comments_do_not_end_a_function(self):
        text = "func tricky() {\n\ttext := `\n}\n`\n\t// }\n\tletter := '}'\n\tother := \"}\"\n" + "\tx := 1\n" * 43 + "}\n"
        self.assertEqual(
            size.problems({"tools/invented/main.go": text}, size.Exceptions()),
            ["tools/invented/main.go:1: function tricky has 51 lines, more than 50"],
        )

    def test_eng_1_3_go_test_files_are_not_counted_but_stay_under_600_lines(self):
        self.assertEqual(size.problems({"tools/invented/main_test.go": go_function("TestLong", 80)}, size.Exceptions()), [])
        self.assertEqual(
            size.problems({"tools/invented/main_test.go": go_function("TestLong", 601)}, size.Exceptions()),
            ["tools/invented/main_test.go: 601 lines in all, more than 600"],
        )
        self.assertEqual(
            size.problems({"tools/invented/main.go": "var x = 1\n" * 401}, size.Exceptions()),
            ["tools/invented/main.go: 401 lines, more than 400"],
        )

    def test_eng_1_3_other_files_are_not_code(self):
        self.assertEqual(size.problems({"spec/README.md": "line\n" * 700}, size.Exceptions()), [])


if __name__ == "__main__":
    unittest.main()
