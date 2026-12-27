//! The issuing helper (PRC-5.3, NET-2.9): who may ask for what, and where the root key is at every moment.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use ornis_authority::{Certificate, LeafRequest, RecoveryKey, SealedKey};
use ornis_clock::{Clock, FixedClock};
use ornis_durable::{Disk, Fault, FileName, MemoryLog, SimulatedDisk};
use ornis_issuing_helper::{
    AUTHORITY_FILE, Asker, CHALLENGES_FILE, Challenges, Domain, Helper, Kept, KeptAuthority, KeptPermission,
    PERMISSION_FILE, ROOT_KEY_PREFIX, SimulatedDns,
};
use ornis_names::{InstallationName, Service, ServiceName};
use ornis_random::CountingRandomness;
use schema::is_valid;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;

const TASK: &str = "000102030405060708090a0b0c0d0e0f";
/// Two invented recovery keys, which open nothing outside the tests.
const RECOVERY: &str = include_str!("../../ornis-authority/tests/recovery-key-of-the-tests.txt");
const OTHER: &str = include_str!("../../ornis-authority/tests/other-recovery-key-of-the-tests.txt");

/// The helper on a disk in memory.
struct World {
    disk: SimulatedDisk,
    log: MemoryLog,
}

fn clock() -> FixedClock {
    FixedClock::at_unix_seconds(1_800_000_000)
}

fn recovery(text: &str) -> RecoveryKey {
    RecoveryKey::parse(text.trim()).expect("a recovery key")
}

/// The recipient of a recovery key, as text.
fn recipient(text: &str) -> String {
    let shown = format!("{:?}", recovery(text).recipient());
    let shown = shown
        .strip_prefix("RecoveryRecipient(")
        .and_then(|rest| rest.strip_suffix(')'));
    shown.expect("a recipient").to_owned()
}

fn message(operation: &Value) -> Vec<u8> {
    json!({ "version": 1, "task": TASK, "operation": operation })
        .to_string()
        .into_bytes()
}

impl World {
    fn new() -> Self {
        Self {
            disk: SimulatedDisk::new(),
            log: MemoryLog::default(),
        }
    }

    /// One with the authority of `office`.
    fn office() -> Self {
        let world = Self::new();
        assert_eq!(
            world.ask(&json!({ "kind": "create", "installation": "office" }))["outcome"],
            "done"
        );
        world
    }

    /// One whose root key is sealed.
    fn sealed() -> Self {
        let world = Self::office();
        assert_eq!(world.ask(&seal(RECOVERY))["outcome"], "done");
        world
    }

    /// The helper, as each start of its program makes it.
    fn helper(&self) -> Helper {
        let kept = Kept::new(Arc::new(self.disk.clone()));
        let dns = Arc::new(SimulatedDns::default());
        let domain = Domain::new(
            kept.clone(),
            dns,
            Arc::new(CountingRandomness::starting_at(0)),
            Arc::new(FixedClock::at_unix_seconds(1_800_000_000)),
        );
        Helper::new(kept, domain, Arc::new(clock()), Arc::new(self.log.clone()))
    }

    fn raw(&self, asker: Asker, message: &[u8]) -> Value {
        serde_json::from_slice(&self.helper().answer(asker, message)).expect("JSON")
    }

    fn ask(&self, operation: &Value) -> Value {
        self.raw(Asker::Ornis, &message(operation))
    }

    fn sign(&self, request: &str) -> Value {
        self.raw(Asker::Updater, &message(&json!({ "kind": "sign", "request": request })))
    }

    fn files(&self) -> Vec<(String, String)> {
        let files = self.disk.files().expect("readable").into_iter();
        files
            .map(|(name, _)| {
                let bytes = self.disk.read(&name).expect("readable").expect("a file");
                (name.as_str().to_owned(), String::from_utf8_lossy(&bytes).into_owned())
            })
            .collect()
    }

    /// The names of the files with an open root key.
    fn open_root_keys(&self) -> Vec<String> {
        let files = self.files().into_iter();
        files
            .map(|(name, _)| name)
            .filter(|name| name.starts_with(ROOT_KEY_PREFIX))
            .collect()
    }

    fn authority(&self) -> Option<KeptAuthority> {
        Kept::new(Arc::new(self.disk.clone())).authority().expect("readable")
    }
}

fn seal(recovery: &str) -> Value {
    json!({ "kind": "seal", "recipient": recipient(recovery) })
}

fn refused(reason: &str) -> Value {
    json!({ "version": 1, "outcome": "refused", "reason": reason, "authority": null, "chain": null })
}

fn request(label: &str) -> String {
    let installation = InstallationName::parse(label).expect("a name");
    let name = ServiceName::new(&installation, Service::BundledProvider);
    LeafRequest::new(&name).expect("a request").request
}

#[test]
fn prc_5_3_the_updater_gets_a_leaf_of_the_installation_and_ornis_none() {
    let world = World::office();
    let asked = request("office");
    let chain = world.sign(&asked)["chain"].as_str().expect("a chain").to_owned();
    assert_eq!(chain.matches("BEGIN CERTIFICATE").count(), 2);
    assert!(!chain.contains("PRIVATE"));
    // An `ornis` that was taken over asks for a certificate for a key of its own.
    let wrong = world.raw(Asker::Ornis, &message(&json!({ "kind": "sign", "request": asked })));
    assert_eq!(wrong, refused("invalid"));
    // The updater also learns which root there is (PRC-5.2, operation 4), and asks for nothing else.
    let described = world.raw(Asker::Updater, &message(&json!({ "kind": "describe" })));
    assert_eq!(described["authority"]["installation"], "office");
    for operation in [
        json!({ "kind": "create", "installation": "office" }),
        json!({ "kind": "create-again", "installation": "office" }),
        seal(RECOVERY),
        json!({ "kind": "renew-intermediate", "recovery": RECOVERY.trim() }),
        json!({ "kind": "describe-permission" }),
        json!({ "kind": "undo-permit" }),
    ] {
        assert_eq!(world.raw(Asker::Updater, &message(&operation)), refused("invalid"));
    }
}

#[test]
fn prc_5_3_case_20_any_other_name_and_any_other_thing_is_refused() {
    let world = World::office();
    let files = world.files();
    for wrong in [
        request("other"),
        String::new(),
        "x".repeat(100_000),
        RECOVERY.to_owned(),
    ] {
        assert_eq!(world.sign(&wrong), refused("request"));
    }
    for operation in [
        json!({ "kind": "sign-anything" }),
        json!({ "kind": "describe", "more": 1 }),
        json!({ "kind": "root-key" }),
        json!({ "kind": "seal" }),
        json!({ "kind": "create", "installation": ["office"] }),
    ] {
        assert_eq!(world.ask(&operation), refused("invalid"), "{operation}");
    }
    let whole = message(&json!({ "kind": "describe" }));
    for cut in 0..whole.len() {
        assert_eq!(world.raw(Asker::Ornis, &whole[..cut]), refused("invalid"));
    }
    assert_eq!(world.files(), files, "nothing changed");
    assert_eq!(World::new().sign(&request("office")), refused("absent"));
}

#[test]
fn prc_5_3_the_label_is_recorded_and_another_waits_for_a_new_authority() {
    let world = World::office();
    let before = world.ask(&json!({ "kind": "describe" }));
    assert_eq!(before["authority"]["installation"], "office");
    // The same again changes nothing: a task may repeat it after a cut.
    assert_eq!(
        world.ask(&json!({ "kind": "create", "installation": "office" })),
        before
    );
    let other = json!({ "kind": "create", "installation": "other" });
    assert_eq!(world.ask(&other), refused("another-installation"));
    for wrong in ["", "ab", "-office", "office.example", "OFFICE", "office\u{0}"] {
        for kind in ["create", "create-again"] {
            assert_eq!(
                world.ask(&json!({ "kind": kind, "installation": wrong })),
                refused("name")
            );
        }
    }
    let again = world.ask(&json!({ "kind": "create-again", "installation": "other" }));
    assert_eq!(again["authority"]["installation"], "other");
    assert_ne!(again["authority"]["root"], before["authority"]["root"]);
    assert_eq!(world.open_root_keys().len(), 1, "the root key of before is erased");
    assert_eq!(world.sign(&request("office")), refused("request"));
    assert_eq!(world.sign(&request("other"))["outcome"], "done");
}

#[test]
fn net_2_9_case_12_after_sealing_only_the_sealed_copy_of_the_root_key_is_left() {
    let world = World::office();
    let open = world.open_root_keys();
    let name = FileName::new(&open[0]).expect("a name");
    let key = world.disk.read(&name).expect("readable").expect("a file");
    let key = String::from_utf8(key).expect("text");
    let inside = key.lines().nth(1).expect("a line").to_owned();
    // While it is open, only its own file has it.
    let with_it = |files: &[(String, String)]| files.iter().filter(|(_, text)| text.contains(&inside)).count();
    assert_eq!(with_it(&world.files()), 1);
    let answer = world.ask(&seal(RECOVERY));
    assert_eq!((answer["outcome"].as_str(), with_it(&world.files())), (Some("done"), 0));
    assert!(world.open_root_keys().is_empty());
    let sealed = answer["authority"]["sealed"]
        .as_str()
        .expect("the sealed key")
        .to_owned();
    let opened = SealedKey::from_text(sealed)
        .expect("sealed")
        .open(&recovery(RECOVERY))
        .expect("opened");
    assert_eq!(opened.expose_pem(), key);
    // It is sealed once: nobody seals it to a key of their own afterwards.
    assert_eq!(world.ask(&seal(OTHER)), refused("sealed"));
    // Nothing of it, nor of the intermediate key, is in an answer or in the log.
    let intermediate = world.authority().expect("an authority").intermediate_key;
    let secret = intermediate.text().lines().nth(1).expect("a line");
    let lines: Vec<String> = world.log.lines().iter().map(|line| line.written()).collect();
    for text in lines.into_iter().chain([
        answer.to_string(),
        world.ask(&json!({ "kind": "describe" })).to_string(),
    ]) {
        assert!(
            !text.contains(&inside) && !text.contains(secret) && !text.contains("PRIVATE"),
            "{text}"
        );
    }
}

#[test]
fn net_2_9_case_17_and_sec_5_1_the_recovery_key_opens_what_it_sealed() {
    let world = World::sealed();
    let root = world.ask(&json!({ "kind": "describe" }))["authority"]["root"].clone();
    let intermediate = || world.authority().expect("an authority").intermediate;
    let before = intermediate();
    let renew = |key: &str| world.ask(&json!({ "kind": "renew-intermediate", "recovery": key.trim() }));
    let again = |old: &str, new: &str| {
        world.ask(&json!({ "kind": "seal-again", "recovery": old.trim(), "recipient": recipient(new) }))
    };
    for wrong in [OTHER, "", "age1", "typed by a person"] {
        assert_eq!(renew(wrong), refused("recovery-key"));
        assert_eq!(again(wrong, OTHER), refused("recovery-key"));
    }
    assert_eq!(intermediate(), before);
    assert_eq!(renew(RECOVERY)["authority"]["root"], root);
    assert_ne!(intermediate(), before);
    assert_eq!(world.sign(&request("office"))["outcome"], "done");
    // Rotated: from now on only the new one opens it.
    assert_eq!(again(RECOVERY, OTHER)["authority"]["root"], root);
    assert_eq!(renew(RECOVERY), refused("recovery-key"));
    assert_eq!(renew(OTHER)["outcome"], "done");
    // Without the old one there is a new root, whose key is open until it is sealed.
    let new = world.ask(&json!({ "kind": "create-again", "installation": "office" }));
    assert_ne!(new["authority"]["root"], root);
    assert_eq!(new["authority"]["sealed"], Value::Null);
    assert_eq!(world.ask(&seal(RECOVERY))["outcome"], "done");
    assert!(world.open_root_keys().is_empty());
    let shown: Vec<String> = world.log.lines().iter().map(|line| line.written()).collect();
    assert!(!shown.concat().contains("AGE-SECRET") && !shown.concat().contains("typed by a person"));
    assert_eq!(
        World::office().ask(&json!({ "kind": "renew-intermediate", "recovery": RECOVERY.trim() })),
        refused("not-sealed")
    );
}

/// What must be true after any fault and a start: the authority is whole, an open root key is there exactly
/// when it is not sealed, and it is the key of that root.
fn is_whole(world: &World, when: &str) {
    let Some(authority) = world.authority() else {
        assert!(world.open_root_keys().is_empty(), "{when}");
        return;
    };
    let root = Certificate::from_pem(&authority.root).expect("a root");
    let kept = Kept::new(Arc::new(world.disk.clone()));
    let is_open = kept.root_key(&root).expect("readable").is_some();
    assert_eq!(is_open, authority.sealed_root_key.is_none(), "{when}");
    assert_eq!(world.open_root_keys().len(), usize::from(is_open), "{when}");
    let private = world
        .files()
        .iter()
        .map(|(_, text)| text.matches("BEGIN PRIVATE KEY").count())
        .sum::<usize>();
    let unfinished = world
        .files()
        .iter()
        .filter(|(name, _)| *name == format!("{AUTHORITY_FILE}.new"))
        .count();
    assert!(private <= 1 + usize::from(is_open) + unfinished, "{when}");
    assert_eq!(
        world.sign(&request(&authority.installation))["outcome"],
        "done",
        "{when}"
    );
}

#[test]
fn net_2_9_and_arc_4_4_a_cut_or_a_failure_at_every_byte_leaves_no_root_key_in_clear() {
    let operations: [(fn() -> World, Value); 4] = [
        (World::new, json!({ "kind": "create", "installation": "office" })),
        (
            World::office,
            json!({ "kind": "create-again", "installation": "other" }),
        ),
        (World::office, seal(RECOVERY)),
        (
            World::sealed,
            json!({ "kind": "seal-again", "recovery": RECOVERY.trim(), "recipient": recipient(OTHER) }),
        ),
    ];
    for (prepare, operation) in operations {
        for fault in [
            Fault::Fail,
            Fault::RefuseAfter(9),
            Fault::CutAfter(0),
            Fault::CutAfter(200),
            Fault::CutAfter(9_999),
        ] {
            for call in 0.. {
                assert!(call < 50, "it never ends");
                let world = prepare();
                let before = world.disk.calls();
                world.disk.fault_at(call, fault);
                let answer = world.ask(&operation);
                if world.disk.calls() - before <= call {
                    assert_eq!(answer["outcome"], "done");
                    break;
                }
                world.disk.work_again();
                world.disk.start_again();
                let when = format!("{operation} {fault:?} at the call {call}");
                assert_eq!(world.helper().start(), Ok(()), "{when}");
                is_whole(&world, &when);
                // And it can be asked again.
                let asked = world.ask(&operation);
                let is_done =
                    asked["outcome"] == "done" || asked == refused("sealed") || asked == refused("recovery-key");
                assert!(is_done, "{when}: {asked}");
                is_whole(&world, &when);
            }
        }
    }
}

#[test]
fn net_2_9_case_12b_no_answer_says_sealed_while_the_open_key_is_there() {
    // The calls of a seal: the document and its name, and then the open key, written over and deleted.
    let calls = {
        let world = World::office();
        let before = world.disk.calls();
        world.ask(&seal(RECOVERY));
        world.disk.calls() - before
    };
    assert!(calls >= 4, "{calls}");
    let faults = [Fault::Fail, Fault::RefuseAfter(0)];
    for (call, fault) in (0..calls).flat_map(|call| faults.map(|fault| (call, fault))) {
        // One helper, which nobody starts again.
        let world = World::office();
        let helper = world.helper();
        let ask = |operation: &Value| -> Value {
            serde_json::from_slice(&helper.answer(Asker::Ornis, &message(operation))).expect("JSON")
        };
        world.disk.fault_at(call, fault);
        let mut answer = ask(&seal(RECOVERY));
        // While the disk refuses, no answer says that it is sealed.
        for operation in [seal(RECOVERY), json!({ "kind": "describe" }), seal(OTHER)] {
            if !world.open_root_keys().is_empty() {
                let says_sealed = answer["reason"] == "sealed" || answer["authority"]["sealed"].is_string();
                assert!(!says_sealed, "{call}: {answer}");
            }
            answer = ask(&operation);
        }
        world.disk.work_again();
        let described = ask(&json!({ "kind": "describe" }));
        assert_eq!(described["outcome"], "done", "{call}");
        let is_sealed = described["authority"]["sealed"].is_string();
        assert_eq!(
            world.open_root_keys().is_empty(),
            is_sealed,
            "{call}: the next request deleted it"
        );
    }
}

#[test]
fn net_2_9_the_open_key_is_written_over_in_its_place_and_deleted_also_when_that_fails() {
    let world = World::office();
    let name = FileName::new(&world.open_root_keys()[0]).expect("a name");
    let length = world.disk.read(&name).expect("readable").expect("a file").len();
    world.disk.overwrite(&name).expect("written over");
    assert_eq!(world.disk.read(&name), Ok(Some(vec![0; length])), "as long as it was");
    // The overwriting is the call before the last one of a seal.
    let before = {
        let world = World::office();
        let before = world.disk.calls();
        world.ask(&seal(RECOVERY));
        world.disk.calls() - before - 2
    };
    let world = World::office();
    world.disk.fault_at(before, Fault::Fail);
    let answer = world.ask(&seal(RECOVERY));
    assert_eq!(
        (answer["outcome"].as_str(), answer["reason"].as_str()),
        (Some("failed"), Some("kept"))
    );
    assert!(world.open_root_keys().is_empty(), "deleted all the same");
    assert_eq!(world.ask(&seal(RECOVERY)), refused("sealed"));
}

#[test]
fn arc_1_3_both_calls_and_the_document_have_the_form_of_their_schemas() {
    let contract = |name: &str| -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract").join(name);
        serde_json::from_slice(&std::fs::read(path).expect("a file of the contract")).expect("JSON")
    };
    let answers = contract("answer-1.schema.json");
    for (asker, name) in [(Asker::Ornis, "ornis-request-1"), (Asker::Updater, "updater-request-1")] {
        let schema = contract(&format!("{name}.schema.json"));
        let operations = schema["properties"]["operation"]["oneOf"].as_array().expect("a list");
        let examples = contract(&format!("examples/{name}.json"));
        let examples = examples.as_array().expect("a list");
        assert_eq!(operations.len(), examples.len());
        for example in examples {
            assert!(is_valid(&schema, example), "{example}");
            let answer = World::office().raw(asker, example.to_string().as_bytes());
            assert!(
                is_valid(&answers, &answer) && answer["reason"] != "invalid",
                "{example} {answer}"
            );
        }
    }
    for example in contract("examples/answer-1.json").as_array().expect("a list") {
        assert!(is_valid(&answers, example), "{example}");
    }
    let (schema, example) = (
        contract("authority-1.schema.json"),
        contract("examples/authority-1.json"),
    );
    assert!(is_valid(&schema, &example) && serde_json::from_value::<KeptAuthority>(example).is_ok());
    for (file, name) in [(PERMISSION_FILE, "dns-permission"), (CHALLENGES_FILE, "challenges")] {
        let example = contract(&format!("examples/{name}-1.json"));
        assert!(
            is_valid(&contract(&format!("{name}-1.schema.json")), &example),
            "{file}"
        );
    }
    assert!(serde_json::from_value::<KeptPermission>(contract("examples/dns-permission-1.json")).is_ok());
    assert!(serde_json::from_value::<Challenges>(contract("examples/challenges-1.json")).is_ok());
    let written = serde_json::to_value(World::sealed().authority()).expect("JSON");
    assert!(is_valid(&schema, &written));
    assert!(clock().now() > std::time::SystemTime::UNIX_EPOCH);
}

const OTHER_TASK: &str = "f00102030405060708090a0b0c0d0e0f";

/// `operation` as the task `task` asks for it.
fn ask_as(world: &World, task: &str, operation: &Value) -> Value {
    let message = json!({ "version": 1, "task": task, "operation": operation }).to_string();
    world.raw(Asker::Ornis, message.as_bytes())
}

/// What a rotation asks for, with the recovery key and without it.
fn changes() -> [Vec<Value>; 3] {
    [
        vec![json!({ "kind": "renew-intermediate", "recovery": RECOVERY.trim() })],
        vec![json!({ "kind": "seal-again", "recovery": RECOVERY.trim(), "recipient": recipient(OTHER) })],
        vec![json!({ "kind": "create-again", "installation": "office" }), seal(OTHER)],
    ]
}

#[test]
fn sec_5_4_case_5d_the_task_that_changed_the_authority_brings_it_back_without_the_recovery_key() {
    let (keep, undo) = (json!({ "kind": "keep-authority" }), json!({ "kind": "undo-authority" }));
    let change = json!({ "kind": "describe-change" });
    assert_eq!(World::office().ask(&keep), refused("not-sealed"));
    assert_eq!(World::new().ask(&keep), refused("absent"));
    for (index, operations) in changes().iter().enumerate() {
        for done in 0..=operations.len() {
            let world = World::sealed();
            let before = world.files();
            // Twice, as a task that repeats a step.
            for _ in 0..2 {
                assert_eq!(world.ask(&keep)["outcome"], "done");
            }
            for operation in &operations[..done] {
                assert_eq!(world.ask(operation)["outcome"], "done");
            }
            let is_sealed_again = index > 0 && done == operations.len();
            assert_eq!(world.ask(&change)["replaced_by"].is_string(), is_sealed_again);
            // Another task neither brings it back nor forgets it.
            for kind in ["undo-authority", "forget-authority"] {
                assert_eq!(ask_as(&world, OTHER_TASK, &json!({ "kind": kind }))["outcome"], "done");
            }
            for _ in 0..2 {
                assert_eq!(world.ask(&undo)["outcome"], "done");
            }
            assert_eq!(world.files(), before, "{index}: as it was");
            assert_eq!(world.sign(&request("office"))["outcome"], "done");
        }
    }
}

#[test]
fn sec_5_4_case_5d_what_a_task_forgets_never_comes_back_and_its_keys_are_nowhere() {
    let world = World::sealed();
    let earlier = world.authority().expect("an authority").intermediate_key;
    let earlier = earlier.text().lines().nth(1).expect("a line").to_owned();
    let has_it = |world: &World| world.files().iter().any(|(_, text)| text.contains(&earlier));
    world.ask(&json!({ "kind": "keep-authority" }));
    let renewed = world.ask(&changes()[0][0]);
    assert!(has_it(&world) && !renewed.to_string().contains(&earlier));
    for _ in 0..2 {
        assert_eq!(world.ask(&json!({ "kind": "forget-authority" }))["outcome"], "done");
    }
    assert!(!has_it(&world));
    let now = world.files();
    world.ask(&json!({ "kind": "undo-authority" }));
    assert_eq!(world.files(), now);
}

#[test]
fn sec_5_3_and_arc_4_4_a_cut_at_every_call_of_a_rotation_leaves_one_authority_that_can_be_undone() {
    for operations in &changes() {
        for call in 0.. {
            assert!(call < 60, "it never ends");
            let world = World::sealed();
            let before = world.files();
            let calls = world.disk.calls();
            world.disk.fault_at(call, Fault::CutAfter(200));
            let keep = json!({ "kind": "keep-authority" });
            let asked = std::iter::once(&keep).chain(operations);
            let done = asked
                .map(|operation| world.ask(operation)["outcome"].clone())
                .all(|outcome| outcome == "done");
            let is_over = done && world.disk.calls() - calls <= call;
            world.disk.start_again();
            assert_eq!(world.helper().start(), Ok(()), "the call {call}");
            assert_eq!(world.sign(&request("office"))["outcome"], "done", "the call {call}");
            assert_eq!(world.ask(&json!({ "kind": "undo-authority" }))["outcome"], "done");
            let is_unfinished = |file: &(String, String)| !file.0.ends_with(".new");
            let now: Vec<_> = world.files().into_iter().filter(is_unfinished).collect();
            assert_eq!(now, before, "the call {call}");
            if is_over {
                break;
            }
        }
    }
}
