//! The local call and the file of the helper are contracts (ARC-1.3, ARC-2.5): what it reads and writes is what their
//! schemas say, and nothing more.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
mod support;

use ornis_backup_helper::{Authority, Refusal, parse};
use ornis_random::TaskIdentifier;
use schema::is_valid;
use serde_json::{Value, json};
use std::path::Path;
use support::{TASK, World, simulated};

fn contract(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract").join(name);
    serde_json::from_slice(&std::fs::read(path).expect("a file of the contract")).expect("JSON")
}

#[test]
fn arc_1_3_every_operation_of_the_schema_is_read_and_every_answer_is_of_its_schema() {
    let (requests, answers) = (contract("request-1.schema.json"), contract("answer-1.schema.json"));
    let examples = contract("examples/request-1.json");
    let examples = examples.as_array().expect("a list");
    let operations = requests["properties"]["operation"]["oneOf"].as_array().expect("a list");
    for operation in operations {
        let kind = &operation["properties"]["kind"]["const"];
        assert!(
            examples.iter().any(|request| request["operation"]["kind"] == *kind),
            "{kind}"
        );
    }
    let world = World::new();
    for request in examples {
        assert!(is_valid(&requests, request), "{request}");
        let operation = &request["operation"];
        let answer = if operation["kind"] == "allow-new-recovery-key" {
            world.administrator(operation)
        } else {
            world.ask(operation)
        };
        assert!(is_valid(&answers, &answer), "{answer}");
        assert_ne!(answer["reason"], "invalid", "{request}");
    }
    for answer in contract("examples/answer-1.json").as_array().expect("a list") {
        assert!(is_valid(&answers, answer), "{answer}");
    }
}

#[test]
fn arc_1_3_case_2_an_unknown_version_operation_or_field_does_nothing() {
    let good = json!({ "version": 1, "task": TASK, "operation": { "kind": "copy", "module": "ceyx" } });
    assert!(parse(good.to_string().as_bytes()).is_some());
    let change = |pointer: &str, value: Value| {
        let mut changed = good.clone();
        *changed.pointer_mut(pointer).expect("a member") = value;
        changed.to_string()
    };
    let long = "A".repeat(2000);
    for wrong in [
        String::new(),
        "null".into(),
        change("/version", json!(2)),
        change("/task", json!("0")),
        change("/operation", json!({ "kind": "restore" })),
        change("/operation", json!({ "kind": "copy" })),
        change(
            "/operation",
            json!({ "kind": "copy", "module": "ceyx", "path": "/etc" }),
        ),
        change("/operation", json!({ "kind": "check", "recovery": long })),
        change("/operation", json!({ "kind": "backup", "recipient": "age1pq1" })),
        format!("{good} {good}"),
    ] {
        assert!(parse(wrong.as_bytes()).is_none(), "{wrong}");
    }
}

#[test]
fn arc_2_5_the_file_of_the_keys_has_the_form_of_its_schema() {
    let world = World::new();
    let schema = contract("keys-1.schema.json");
    let _key = world.first_key();
    let kept: Value = serde_json::from_str(&world.kept_text()).expect("JSON");
    assert!(is_valid(&schema, &kept));
    let example = contract("examples/keys-1.json");
    assert!(is_valid(&schema, &example));
    let kept_members: Vec<&String> = kept.as_object().expect("an object").keys().collect();
    let known: Vec<&String> = example.as_object().expect("an object").keys().collect();
    assert_eq!(kept_members, known);
}

/// What is kept while a restore goes on has the form of its schemas, before and after it is written.
#[test]
fn arc_2_5_and_bkp_5_7_the_files_of_a_restore_have_the_form_of_their_schemas() {
    let world = World::new();
    let key = world.first_key().expose().to_string();
    let keys = simulated::Thing::File(world.kept_text().into_bytes());
    let folder = world.layout.secrets(ornis_module::Owner::BackupHelper);
    world.places.put(&folder, "keys.json", keys);
    let (backup, made) = world.backup();
    for operation in [
        json!({ "kind": "check-restore", "recovery": key, "fingerprint": made["fingerprint"] }),
        json!({ "kind": "begin-restore" }),
        json!({ "kind": "put-restored", "lost": [] }),
    ] {
        let mut pipe = support::Pipe {
            gives: backup.clone(),
            ..support::Pipe::default()
        };
        let answer = world.ask_as(TASK, &operation, &mut pipe);
        assert_eq!(answer["outcome"], "done", "{answer}");
        assert!(is_valid(&contract("answer-1.schema.json"), &answer), "{answer}");
    }
    for (name, file) in [("restore", "restore.json"), ("restore-before", "before.json")] {
        let schema = contract(&format!("{name}-1.schema.json"));
        assert!(is_valid(&schema, &contract(&format!("examples/{name}-1.json"))));
        let kept = world.kept_document(file);
        assert!(is_valid(&schema, &kept), "{name}");
    }
}

#[test]
fn prc_5_6_and_net_2_9_what_the_issuing_helper_says_is_read_and_no_other() {
    let task = TaskIdentifier::parse(TASK).expect("an identifier");
    let issuing = |name: &str| contract(&format!("../../ornis-issuing-helper/contract/{name}"));
    let question: Value = serde_json::from_slice(&Authority::question(task)).expect("JSON");
    assert!(is_valid(&issuing("updater-request-1.schema.json"), &question));
    let answers = issuing("examples/answer-1.json");
    let read = |answer: &Value| Authority::read(answer.to_string().as_bytes());
    let with_a_root = answers
        .as_array()
        .expect("a list")
        .iter()
        .find(|answer| !answer["authority"].is_null());
    let told = read(with_a_root.expect("one")).expect("read").expect("an authority");
    assert!(!told.root.is_empty());
    let refused = |reason: &str| {
        let answer = json!({ "version": 1, "outcome": "refused", "reason": reason, "authority": null, "chain": null });
        read(&answer)
    };
    assert_eq!(refused("absent"), Ok(None));
    assert_eq!(refused("kept"), Err(Refusal::Authority));
    assert_eq!(read(&json!({ "outcome": "done" })), Err(Refusal::Authority));
}
