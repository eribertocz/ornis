//! The local call and the files of the updater are contracts (ARC-1.3, ARC-2.5): what it reads and
//! writes is what their schemas say, and nothing more.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_local_call::{Caller, CallerKind, MESSAGE_LIMIT, Pieces, Receiver, SimulatedCaller, simulated_line};
use ornis_module::Hold;
use ornis_updater::{
    ADDRESS_FILE, AddressRecord, INSTALLED_FILE, Installed, JOURNAL_FILE, Journal, PERMISSION_FILE, RENEWAL_FILE,
    Renewal, SIGNING_KEYS_FILE, Settling, SigningKeys, parse, serve_calls,
};
use serde_json::{Value, json};
use std::path::Path;
use support::schema::is_valid;
use support::{FixedSource, TASK, World, task, uninstallation};

fn contract(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract").join(name);
    serde_json::from_slice(&std::fs::read(path).expect("a file of the contract")).expect("JSON")
}

/// The same of the files that it keeps, whose forms are beside the code of their own crate.
fn kept_contract(name: &str) -> Value {
    contract(&format!("../../ornis-updater-files/contract/{name}"))
}

fn requests() -> Vec<Value> {
    contract("examples/request-1.json").as_array().expect("a list").clone()
}

#[test]
fn arc_1_3_every_operation_of_the_schema_is_read_and_every_answer_is_of_its_schema() {
    let (schema, answers) = (contract("request-1.schema.json"), contract("answer-1.schema.json"));
    let world = World::installed("schema");
    let operations = schema["properties"]["operation"]["oneOf"].as_array().expect("a list");
    for operation in operations {
        let kind = &operation["properties"]["kind"]["const"];
        assert!(
            requests().iter().any(|request| request["operation"]["kind"] == *kind),
            "{kind}"
        );
    }
    for request in requests() {
        assert!(is_valid(&schema, &request), "{request}");
        assert!(parse(request.to_string().as_bytes()).is_some(), "{request}");
        let answer = world.ask_raw(request.to_string().as_bytes());
        assert!(is_valid(&answers, &answer), "{answer}");
        assert_ne!(answer["reason"], "invalid", "{request}");
    }
    for answer in contract("examples/answer-1.json").as_array().expect("a list") {
        assert!(is_valid(&answers, answer));
    }
}

/// `request` with one thing wrong in each place: another field, one less, or another type.
fn wrong(request: &Value) -> Vec<Value> {
    fn change(value: &Value, wrong: &mut Vec<Value>) {
        if let Value::Object(object) = value {
            let mut more = object.clone();
            more.insert("invented".into(), json!(1));
            wrong.push(Value::Object(more));
            for (name, member) in object {
                let mut less = object.clone();
                less.remove(name);
                wrong.push(Value::Object(less));
                let mut inner = vec![json!({ "of": "another type" })];
                change(member, &mut inner);
                for member in inner {
                    let mut other = object.clone();
                    other.insert(name.clone(), member);
                    wrong.push(Value::Object(other));
                }
            }
        }
    }
    let mut all = Vec::new();
    change(request, &mut all);
    all
}

#[test]
fn arc_1_3_case_2_an_unknown_version_operation_or_field_does_nothing() {
    let schema = contract("request-1.schema.json");
    let world = World::installed("unknown");
    let calls = world.power.calls();
    let mut messages: Vec<String> = Vec::new();
    for request in requests() {
        for wrong in wrong(&request) {
            // The one thing that may be left out says the same as `null`.
            if wrong["operation"]["kind"] == "prepare-address" && wrong["operation"].get("root").is_none() {
                continue;
            }
            assert!(!is_valid(&schema, &wrong), "{wrong}");
            messages.push(wrong.to_string());
        }
    }
    let uninstall = uninstallation();
    messages.extend([
        String::new(),
        "null".into(),
        "[]".into(),
        uninstall.replace("uninstall", "run"),
        uninstall.replace("\"version\":1", "\"version\":2"),
        uninstall.replace("\"version\":1", "\"version\":1,\"version\":1"),
        uninstall.replace(TASK, "0"),
        format!("{uninstall}{uninstall}"),
        format!("{uninstall} x"),
    ]);
    for message in messages {
        for caller in [CallerKind::Account, CallerKind::Administrator] {
            let answer = world.ask_raw_as(caller, message.as_bytes());
            assert_eq!(
                (&answer["outcome"], &answer["reason"]),
                (&json!("refused"), &json!("invalid")),
                "{message}"
            );
        }
    }
    assert_eq!(world.power.calls(), calls, "nothing was done");
}

#[test]
fn arc_1_3_case_1_and_case_2_a_stranger_does_not_reach_it_and_no_message_of_2_mib() {
    let world = World::installed("line");
    let message = uninstallation();
    let settling = Settling::new(world.updater());
    assert!(settling.try_to_start(&FixedSource::new(), true));
    let calls = world.power.calls();
    let (stranger, mut receiver) = simulated_line(("another", "root"), ("root", "ornis"));
    std::thread::scope(|scope| {
        let asked = scope.spawn(|| stranger.call_with(message.as_bytes(), &mut Nothing));
        assert!(receiver_answers_none(&mut receiver, &settling));
        drop(receiver);
        assert!(asked.join().expect("ended").is_err());
    });
    assert_eq!(world.power.calls(), calls);
    // `ornis` reaches it, and may not remove the installation; an administrator may (case 9b of the console).
    let asked = |caller: &SimulatedCaller| -> Value {
        assert!(caller.call_with(&vec![b' '; 2 * MESSAGE_LIMIT], &mut Nothing).is_err());
        serde_json::from_slice(&caller.call_with(message.as_bytes(), &mut Nothing).expect("answered")).expect("JSON")
    };
    let (ornis, receiver) = simulated_line(("ornis", "root"), ("root", "ornis"));
    let mut receiver = receiver.and_administrator("administrator");
    std::thread::scope(|scope| {
        let answered = scope
            .spawn(|| receiver.serve_next_with(&mut |caller, bytes, stream| settling.answer(caller, bytes, stream)));
        assert_eq!(asked(&ornis)["reason"], "wrong-caller");
        assert_eq!(answered.join().expect("ended"), Ok(()));
    });
    assert_eq!(world.power.calls(), calls);
    let (administrator, receiver) = simulated_line(("administrator", "root"), ("root", "ornis"));
    let mut receiver = receiver.and_administrator("administrator");
    std::thread::scope(|scope| {
        // It ends by itself once it has removed itself.
        let serving = scope.spawn(|| serve_calls(&mut receiver, &settling));
        assert_eq!(asked(&administrator)["outcome"], "done");
        serving.join().expect("ended");
    });
    assert!(world.is_bare());
}

/// No large content beside a call.
struct Nothing;

impl Pieces for Nothing {
    fn take(&mut self, _: &[u8]) -> std::io::Result<()> {
        unreachable!("the updater gives none")
    }

    fn give(&mut self) -> std::io::Result<Vec<u8>> {
        unreachable!("the updater asks for none")
    }
}

/// Whether the next connection of `receiver` ends without an answer.
fn receiver_answers_none(receiver: &mut dyn Receiver, _updater: &Settling) -> bool {
    let mut never = |_: &[u8]| unreachable!("a stranger is never served");
    receiver.serve_next(&mut never).is_err()
}

#[test]
fn prc_5_8_the_files_of_the_updater_have_the_form_of_their_schemas() {
    let world = World::new("files");
    // Cut the power while the services are made: the journal says so.
    world.power.fault_at(20, ornis_services::SystemFault::CutBefore);
    assert!(world.updater().install(task(), &FixedSource::new()).is_err());
    let journal = world.kept(JOURNAL_FILE).expect("a journal");
    world.power.start_again();
    world.updater().install(task(), &FixedSource::new()).expect("installed");
    let root = support::network::authority().root.pem();
    let prepared = world.ask(&support::network::address(Some(root), &[80, 443, 9443, 5353]));
    assert_eq!(prepared["outcome"], "done");
    let opened = world.ask(&json!({ "kind": "open-for-ornis", "services": ["accipiter"] }));
    assert_eq!(opened["outcome"], "done");
    let code = json!({ "kind": "record-signing-key", "fingerprint": "0f".repeat(32) });
    let recorded = world.ask_with(CallerKind::Administrator, &code, support::Given::default());
    assert_eq!(recorded["outcome"], "done");
    let renewed = World::new("renewal");
    renewed.rows.bring_the_provider();
    renewed
        .updater()
        .install(task(), &FixedSource::new())
        .expect("installed");
    assert_eq!(
        renewed.ask(&json!({ "kind": "provider", "on": true }))["outcome"],
        "done"
    );
    // Cut the power in the middle of the renewal: its file says so.
    renewed.power.fault_at(4, ornis_services::SystemFault::CutBefore);
    assert_eq!(renewed.ask(&json!({ "kind": "renew-provider" }))["outcome"], "failed");
    let files = [
        ("journal-1", journal),
        ("renewal-1", renewed.kept(RENEWAL_FILE).expect("a file")),
        ("installed-1", world.kept(INSTALLED_FILE).expect("a file")),
        ("permission-1", world.kept(PERMISSION_FILE).expect("a file")),
        ("address-1", world.kept(ADDRESS_FILE).expect("a file")),
        ("signing-keys-1", world.kept(SIGNING_KEYS_FILE).expect("a file")),
    ];
    for (name, written) in files {
        let schema = kept_contract(&format!("{name}.schema.json"));
        assert!(is_valid(&schema, &written), "{written}");
        let example = kept_contract(&format!("examples/{name}.json"));
        assert!(is_valid(&schema, &example), "{example}");
        let text = example.to_string();
        let read = match name {
            "journal-1" => serde_json::from_str::<Journal>(&text).is_ok(),
            "installed-1" => serde_json::from_str::<Installed>(&text).is_ok(),
            "renewal-1" => serde_json::from_str::<Renewal>(&text).is_ok(),
            "signing-keys-1" => serde_json::from_str::<SigningKeys>(&text).is_ok(),
            "address-1" => serde_json::from_str::<AddressRecord>(&text).is_ok(),
            _ => serde_json::from_str::<Hold>(&text).is_ok(),
        };
        assert!(read, "{name}");
    }
    let installed = world.kept(INSTALLED_FILE).expect("a file");
    assert_eq!(installed, kept_contract("examples/installed-1.json"));
}
