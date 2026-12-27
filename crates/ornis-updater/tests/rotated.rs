//! The client secrets of a rotation (SEC-5.3): the updater brings back what a task replaced, or forgets it, after any cut.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::Module;
use ornis_module::Owner;
use ornis_services::SystemFault;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use support::World;

const OTHER_TASK: &str = "f00102030405060708090a0b0c0d0e0f";
const SECOND: &str = "ornis";

fn write(module: &str, secret: Value) -> Value {
    json!({ "kind": "write-secret", "module": module, "secret": secret })
}

/// The new client secret `value` of a module in its issuer, or of `ornis` itself.
fn rotate(module: &str, value: &str) -> Value {
    let issuer = (module != SECOND).then_some("bundled");
    write(
        module,
        json!({ "kind": "rotated-client", "issuer": issuer, "value": value }),
    )
}

fn end(module: &str, kind: &str) -> Value {
    write(module, json!({ "kind": kind }))
}

/// Every secret of the two services, by its file.
fn secrets(world: &World) -> BTreeMap<String, String> {
    let secrets = world.ground.secrets().into_iter();
    let of_both = secrets.filter(|(_, (owner, _))| [Owner::Module(Module::Accipiter), Owner::Ornis].contains(owner));
    let named = of_both.map(|(path, (_, bytes))| {
        let name = path.file_name().expect("a name").to_string_lossy().into_owned();
        (name, String::from_utf8_lossy(&bytes).into_owned())
    });
    named.collect()
}

/// An installation whose two clients have a secret.
fn with_secrets(test: &str) -> World {
    let world = World::installed(test);
    let own = json!({ "kind": "given", "key": "provider-client-secret", "value": "EARLIER-OF-ORNIS" });
    let client = json!({ "kind": "client", "issuer": "bundled", "value": "EARLIER-OF-ACCIPITER" });
    for operation in [write("accipiter", client), write(SECOND, own)] {
        assert_eq!(world.ask(&operation)["outcome"], "done");
    }
    world
}

#[test]
fn sec_5_4_case_5d_a_client_secret_comes_back_or_is_forgotten_only_for_the_task_that_replaced_it() {
    let world = with_secrets("rotated");
    let before = secrets(&world);
    for module in ["accipiter", SECOND] {
        for value in ["NEW-ONE", "NEWER-ONE"] {
            assert_eq!(world.ask(&rotate(module, value))["outcome"], "done");
        }
        for kind in ["undo-rotated", "settle-rotated"] {
            assert_eq!(world.ask_in(OTHER_TASK, &end(module, kind))["outcome"], "done");
        }
    }
    let now = secrets(&world);
    assert_eq!(now.values().filter(|text| *text == "NEWER-ONE").count(), 2);
    for module in ["accipiter", SECOND, "accipiter"] {
        assert_eq!(world.ask(&end(module, "undo-rotated"))["outcome"], "done");
    }
    assert_eq!(secrets(&world), before, "the first ones, and nothing else");
    for module in ["accipiter", SECOND] {
        world.ask(&rotate(module, "NEW-ONE"));
        assert_eq!(world.ask(&end(module, "settle-rotated"))["outcome"], "done");
        world.ask(&end(module, "undo-rotated"));
    }
    let settled = secrets(&world);
    assert_eq!(settled.len(), before.len());
    assert!(settled.values().all(|text| !text.contains("EARLIER")));
    // One that had none has none again.
    let world = World::installed("rotated-without");
    let before = secrets(&world);
    world.ask(&rotate(SECOND, "NEW-ONE"));
    world.ask(&end(SECOND, "undo-rotated"));
    assert_eq!(secrets(&world), before);
}

#[test]
fn prc_5_7_case_22f_a_rotated_secret_goes_only_where_the_sheet_says_and_is_shown_nowhere() {
    let world = with_secrets("rotated-places");
    let before = secrets(&world);
    let rotated = |issuer: Value| json!({ "kind": "rotated-client", "issuer": issuer, "value": "NEW-ONE" });
    for wrong in [
        write("accipiter", rotated(Value::Null)),
        write(SECOND, rotated(json!("bundled"))),
        write("accipiter", rotated(json!("../ornis"))),
        write("provider", rotated(Value::Null)),
        write("ornis-updater", rotated(Value::Null)),
        end("provider", "undo-rotated"),
        end("../ornis", "settle-rotated"),
    ] {
        assert_eq!(world.ask(&wrong)["reason"], "unknown", "{wrong}");
    }
    assert_eq!(secrets(&world), before);
    let answers = [rotate("accipiter", "NEW-ONE"), end("accipiter", "undo-rotated")].map(|asked| world.ask(&asked));
    let said = format!("{answers:?}{:?}", world.log.lines());
    assert!(!said.contains("NEW-ONE") && !said.contains("EARLIER"));
}

#[test]
fn sec_5_3_and_arc_4_4_after_a_fault_at_every_call_the_secret_is_whole_and_the_same_task_ends_it() {
    let faults = [
        SystemFault::Fail,
        SystemFault::FailAfter,
        SystemFault::CutBefore,
        SystemFault::CutAfter,
    ];
    for (last, wanted) in [("undo-rotated", "EARLIER-OF-ACCIPITER"), ("settle-rotated", "NEW-ONE")] {
        for (number, fault) in faults.into_iter().enumerate() {
            for call in 0.. {
                assert!(call < 60, "it never ends");
                let world = with_secrets(&format!("{last}-{number}-{call}"));
                let count = secrets(&world).len();
                let calls = world.power.calls();
                world.power.fault_at(call, fault);
                let rotated = world.ask(&rotate("accipiter", "NEW-ONE"))["outcome"] == "done";
                // A task settles only what it did.
                let last = if rotated { last } else { "undo-rotated" };
                world.ask(&end("accipiter", last));
                let is_over = world.power.calls() - calls <= call && !world.power.is_off();
                world.power.start_again();
                let place = "identity.issuers.bundled.client_secret";
                let when = format!("{last} {fault:?} at the call {call}");
                let now = secrets(&world);
                assert!(
                    ["EARLIER-OF-ACCIPITER", "NEW-ONE"].contains(&now[place].as_str()),
                    "{when}"
                );
                assert_eq!(world.ask(&end("accipiter", last))["outcome"], "done", "{when}");
                let wanted = if rotated { wanted } else { "EARLIER-OF-ACCIPITER" };
                let now = secrets(&world);
                assert_eq!((now[place].as_str(), now.len()), (wanted, count), "{when}");
                if is_over {
                    break;
                }
            }
        }
    }
}
