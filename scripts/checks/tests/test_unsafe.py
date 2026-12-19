import unittest

import unsafe

CRATES = {"crates/ornis-plain": "ornis-plain", "crates/ornis-windows": "ornis-windows"}
PLAIN_ROOT = "//! An invented crate.\n#![forbid(unsafe_code)]\n"
WINDOWS_ROOT = "//! An invented system crate.\n#![deny(unsafe_code)]\n\n#[allow(unsafe_code)]\nmod system;\n"


class UnsafeTest(unittest.TestCase):
    def test_eng_1_2_safe_crates_pass(self):
        files = {
            "crates/ornis-plain/src/lib.rs": PLAIN_ROOT + 'const TEXT: &str = "unsafe";\n// unsafe in a comment\n',
            "crates/ornis-windows/src/lib.rs": WINDOWS_ROOT,
            "crates/ornis-windows/src/system.rs": "fn call() {\n    // SAFETY: the invented call has no precondition.\n    unsafe { invented() }\n}\n",
        }
        self.assertEqual(unsafe.problems(files, CRATES), [])

    def test_eng_1_2_case_2_unsafe_in_a_crate_not_listed_in_tec_3_fails(self):
        files = {"crates/ornis-plain/src/lib.rs": PLAIN_ROOT + "fn call() {\n    // SAFETY: none.\n    unsafe { invented() }\n}\n"}
        self.assertEqual(
            unsafe.problems(files, CRATES),
            ["crates/ornis-plain/src/lib.rs:5: unsafe in ornis-plain, a crate not listed in TEC-3"],
        )

    def test_eng_1_2_case_2_a_block_without_safety_comment_fails(self):
        files = {
            "crates/ornis-windows/src/lib.rs": WINDOWS_ROOT,
            "crates/ornis-windows/src/system.rs": "fn call() {\n    // An ordinary comment.\n    unsafe { invented() }\n}\n",
        }
        self.assertEqual(
            unsafe.problems(files, CRATES),
            ["crates/ornis-windows/src/system.rs:3: unsafe without a // SAFETY: comment above it"],
        )

    def test_eng_1_2_a_multi_line_safety_comment_passes(self):
        files = {
            "crates/ornis-windows/src/lib.rs": WINDOWS_ROOT,
            "crates/ornis-windows/src/system.rs": (
                "fn call() {\n    // SAFETY: the invented call has no precondition,\n"
                "    // and its result is checked below.\n    let value = unsafe { invented() };\n}\n"
            ),
        }
        self.assertEqual(unsafe.problems(files, CRATES), [])

    def test_eng_1_2_a_crate_root_without_forbid_fails(self):
        files = {"crates/ornis-plain/src/lib.rs": "//! An invented crate.\n"}
        self.assertEqual(
            unsafe.problems(files, CRATES),
            ["crates/ornis-plain/src/lib.rs: crate root without #![forbid(unsafe_code)]"],
        )

    def test_eng_1_2_a_tec_3_crate_root_without_deny_fails(self):
        files = {"crates/ornis-windows/src/main.rs": "//! An invented crate.\n#[allow(unsafe_code)]\nmod system;\n"}
        self.assertEqual(
            unsafe.problems(files, CRATES),
            ["crates/ornis-windows/src/main.rs: crate root without #![deny(unsafe_code)]"],
        )

    def test_eng_1_2_a_tec_3_crate_allows_unsafe_in_one_module_only(self):
        files = {
            "crates/ornis-windows/src/lib.rs": WINDOWS_ROOT + "#[allow(unsafe_code)]\nmod other;\n",
        }
        self.assertEqual(
            unsafe.problems(files, CRATES),
            ["ornis-windows: allow(unsafe_code) in 2 places, not in one module"],
        )

    def test_eng_1_2_raw_strings_chars_and_lifetimes_are_not_code(self):
        text = PLAIN_ROOT + "fn take<'a>(value: &'a str) -> char {\n    let _ = r#\"unsafe \"quoted\"\"#;\n    '\"'\n}\n"
        self.assertEqual(unsafe.problems({"crates/ornis-plain/src/lib.rs": text}, CRATES), [])

    def test_eng_1_2_the_mask_keeps_lines(self):
        text = "a /* one\n two */ b \"x\ny\" c\n"
        masked = unsafe.mask(text)
        self.assertEqual(masked.count("\n"), text.count("\n"))
        self.assertEqual(masked.split(), ["a", "b", '"', '"', "c"])


if __name__ == "__main__":
    unittest.main()
