//! The files of the record are contracts (ARC-2.5): the newest program reads what every version
//! wrote, and the schemas name what it writes.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_record::{HEAD_FILE, RECORD_FILE, Record};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

fn read(name: &str) -> Vec<u8> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract");
    std::fs::read(folder.join(name)).expect("a file of the contract")
}

fn members(object: &Value) -> BTreeSet<String> {
    object.as_object().expect("an object").keys().cloned().collect()
}

#[test]
fn arc_2_5_case_7_the_record_of_every_version_is_read() {
    let disk = SimulatedDisk::new();
    let file = |name| FileName::new(name).expect("a file name");
    disk.write(&file(RECORD_FILE), &read("examples/record-1.jsonl"))
        .expect("written");
    disk.write(&file(HEAD_FILE), &read("examples/record-head-1.json"))
        .expect("written");
    let (record, examination) = Record::open(Arc::new(disk)).expect("opened");
    assert_eq!((examination.entries, examination.altered), (4, None));
    assert_eq!(record.read(1, 10).expect("read").len(), 4);
}

#[test]
fn arc_2_5_the_schemas_name_the_fields_that_are_written() {
    let examples = [
        ("record-entry-1.schema.json", "examples/record-1.jsonl"),
        ("record-head-1.schema.json", "examples/record-head-1.json"),
    ];
    for (schema, example) in examples {
        let schema: Value = serde_json::from_slice(&read(schema)).expect("a schema");
        assert_eq!(schema["additionalProperties"], Value::Bool(false));
        for line in read(example)
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
        {
            let document: Value = serde_json::from_slice(line).expect("a document");
            assert_eq!(members(&document), members(&schema["properties"]), "{example}");
            let required = schema["required"].as_array().expect("a list");
            let required: BTreeSet<String> = required
                .iter()
                .filter_map(|name| name.as_str().map(str::to_owned))
                .collect();
            assert_eq!(members(&document), required, "{example}");
        }
    }
}
