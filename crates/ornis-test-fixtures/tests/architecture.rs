//! The fixtures are a dev-dependency only (ENG-2.3): no crate of the workspace links them into a
//! program. Read from `cargo metadata`, as the graph of `architecture/crates.toml` is.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use serde_json::Value;
use std::path::Path;
use std::process::Command;

const FIXTURES: &str = "ornis-test-fixtures";

/// Every crate that depends on the fixtures other than as a dev-dependency, with the kind.
fn non_dev_dependents(metadata: &Value) -> Vec<String> {
    let packages = metadata["packages"].as_array().expect("packages is a list");
    packages
        .iter()
        .flat_map(|package| {
            let name = package["name"].as_str().expect("a name");
            let dependencies = package["dependencies"].as_array().expect("dependencies is a list");
            dependencies
                .iter()
                .filter(|dependency| dependency["name"] == FIXTURES && dependency["kind"] != "dev")
                .map(move |dependency| format!("{name} ({})", dependency["kind"].as_str().unwrap_or("normal")))
        })
        .collect()
}

#[test]
fn eng_2_3_no_crate_depends_on_the_fixtures_but_as_a_dev_dependency() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let output = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
            "--manifest-path",
        ])
        .arg(root)
        .output()
        .expect("cargo metadata runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let metadata: Value = serde_json::from_slice(&output.stdout).expect("cargo metadata is JSON");
    assert_eq!(non_dev_dependents(&metadata), Vec::<String>::new());
}

#[test]
fn eng_2_3_a_normal_or_build_dependency_on_the_fixtures_fails() {
    let metadata = serde_json::json!({
        "packages": [
            { "name": "a", "dependencies": [{ "name": FIXTURES, "kind": null }] },
            { "name": "b", "dependencies": [{ "name": FIXTURES, "kind": "build" }] },
            { "name": "c", "dependencies": [{ "name": FIXTURES, "kind": "dev" }] },
        ]
    });
    assert_eq!(non_dev_dependents(&metadata), ["a (normal)", "b (build)"]);
}
