//! `people.json` is a contract (ARC-2.5): the example is read whole, and what is written has the members of the
//! schema and no other.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_access::People;
use serde_json::Value;
use std::collections::BTreeSet;

fn members(object: &Value) -> BTreeSet<&String> {
    object.as_object().expect("an object").keys().collect()
}

/// Whether `written` has in every object exactly the members of `schema`.
fn agrees(schema: &Value, written: &Value, place: &str) {
    match written {
        Value::Object(object) => {
            assert_eq!(members(&schema["properties"]), members(written), "{place}");
            let required = schema["required"].as_array().expect("a list");
            assert_eq!(required.len(), object.len(), "{place}");
            for (name, member) in object {
                agrees(&schema["properties"][name], member, name);
            }
        }
        Value::Array(list) => list.iter().for_each(|one| agrees(&schema["items"], one, place)),
        Value::String(word) => {
            if let Some(words) = schema["enum"].as_array() {
                assert!(words.iter().any(|known| known == word), "{place}: {word}");
            }
        }
        Value::Null => {
            let kinds = schema["type"].as_array().expect("it may be missing");
            assert!(kinds.iter().any(|kind| kind == "null"), "{place}");
        }
        _ => {}
    }
}

#[test]
fn arc_2_5_acs_1_10_the_people_are_written_as_the_schema_says() {
    let schema: Value = serde_json::from_str(include_str!("../contract/people-1.schema.json")).expect("JSON");
    let example = include_str!("../contract/examples/people-1.json");
    let people: People = serde_json::from_str(example).expect("the example is read");
    let written = serde_json::to_value(&people).expect("JSON");
    assert_eq!(written, serde_json::from_str::<Value>(example).expect("JSON"));
    agrees(&schema, &written, "people.json");
    for wrong in [
        "\"version\": 1",
        "\"role\": \"administrator\"",
        "\"standing\": \"active\"",
    ] {
        let other = example.replacen(wrong, "\"version\": 2", 1);
        assert!(serde_json::from_str::<People>(&other).is_err(), "{wrong}");
    }
}
