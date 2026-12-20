//! The `examples` check of CIN-1 (DLV-5.1): every file under `spec/contracts/examples/<name>-<major>/`
//! is valid against `spec/contracts/schemas/<name>-<major>.schema.json`.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use serde_json::Value;
use std::path::{Path, PathBuf};

fn contracts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/contracts")
}

fn json(path: &Path) -> Value {
    let text = std::fs::read_to_string(path).expect("a readable file");
    serde_json::from_str(&text).expect("JSON")
}

fn sorted_entries(directory: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("a readable directory")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    entries.sort();
    entries
}

/// Every problem of the examples: a directory without its schema, or a file not valid against it.
fn problems(contracts: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for directory in sorted_entries(&contracts.join("examples")) {
        let name = directory
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a UTF-8 name");
        let schema_path = contracts.join("schemas").join(format!("{name}.schema.json"));
        if !schema_path.is_file() {
            problems.push(format!("no schema for the examples {name}"));
            continue;
        }
        let validator = jsonschema::validator_for(&json(&schema_path)).expect("a schema that compiles");
        for example in sorted_entries(&directory) {
            for error in validator.iter_errors(&json(&example)) {
                problems.push(format!(
                    "{}: {} at {}",
                    example.display(),
                    error,
                    error.instance_path().as_str()
                ));
            }
        }
    }
    problems
}

#[test]
fn dlv_5_1_every_example_is_valid_against_its_schema() {
    assert_eq!(problems(&contracts()), Vec::<String>::new());
}

#[test]
fn dlv_5_1_the_examples_of_the_release_sheet_and_the_compatibility_table_are_checked() {
    let examples = contracts().join("examples");
    for name in [
        "release-sheet-1/service.json",
        "release-sheet-1/tool.json",
        "compatibility-table-1/table.json",
    ] {
        assert!(examples.join(name).is_file(), "{name}");
    }
}

#[test]
fn dlv_5_1_an_invalid_example_fails_the_check() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dlv_5_1_examples");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("examples/thing-1")).expect("a directory");
    std::fs::create_dir_all(root.join("examples/other-1")).expect("a directory");
    std::fs::create_dir_all(root.join("schemas")).expect("a directory");
    std::fs::write(root.join("schemas/thing-1.schema.json"), r#"{"type": "object"}"#).expect("written");
    std::fs::write(root.join("examples/thing-1/bad.json"), "[]").expect("written");
    let problems = problems(&root);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert_eq!(problems[0], "no schema for the examples other-1");
    assert!(problems[1].contains("bad.json"));
}
