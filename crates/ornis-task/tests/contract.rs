//! The journal and the hold are contracts (ARC-2.5, PRC-7.4): their schemas name exactly the
//! fields that the engine writes.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_durable::{Disk, SimulatedDisk};
use ornis_record::Actor;
use ornis_task::{HOLD_FILE, JOURNAL_FILE};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use support::{STEPS, World, file};

fn contract(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract").join(name);
    serde_json::from_slice(&std::fs::read(path).expect("a file of the contract")).expect("JSON")
}

fn members(object: &Value) -> BTreeSet<&String> {
    object.as_object().expect("an object").keys().collect()
}

#[test]
fn prc_7_4_the_journal_and_the_hold_have_the_fields_of_their_schemas() {
    let disk = SimulatedDisk::new();
    let written = Arc::new(Mutex::new(Vec::new()));
    let (kept, inside) = (written.clone(), disk.clone());
    let world = World::start(Arc::new(disk), STEPS.len()).with(move |step, phase, _| {
        if (step, phase) == ("two", "apply") {
            for name in [JOURNAL_FILE, HOLD_FILE] {
                let bytes = inside.read(&file(name)).expect("readable").expect("a file");
                let document: Value = serde_json::from_slice(&bytes).expect("JSON");
                kept.lock().expect("no panic").push(document);
            }
        }
        Ok(())
    });
    world
        .engine
        .run(&world, &world.assistant(), Actor::ORNIS)
        .expect("done");
    let written = written.lock().expect("no panic");
    let names = [
        ("task-1.schema.json", "examples/task-1.json"),
        ("hold-1.schema.json", "examples/hold-1.json"),
    ];
    for (document, (schema, example)) in written.iter().zip(names) {
        let schema = contract(schema);
        assert_eq!(members(document), members(&schema["properties"]));
        assert_eq!(members(&contract(example)), members(&schema["properties"]));
        assert_eq!(
            schema["required"].as_array().expect("a list").len(),
            members(document).len()
        );
    }
    assert_eq!(
        written[1]["services"],
        serde_json::json!(["service-three", "service-two"])
    );
}
