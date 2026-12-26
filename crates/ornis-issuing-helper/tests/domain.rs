//! The permission to write in the domain and the challenge records, asked by an `ornis` that may have been taken over, on
//! a disk and with a server that fail at any call (NET-3.7, NET-3.8, PRC-7.13).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
#[path = "support/world.rs"]
mod world;

use ornis_durable::{Disk, Fault};
use ornis_issuing_helper::{Asker, CHALLENGES_FILE, DnsFault, PERMISSION_FILE};
use schema::is_valid;
use serde_json::{Value, json};
use world::{KEY, NAME, OTHER_BYTES, OTHER_KEY, OTHER_TASK, TASK, VALUE, World, challenge, permit};

#[test]
fn net_3_7_case_6d_one_value_at_the_name_that_each_zone_gives() {
    for (zone, record) in [
        ("example.com", "_acme-challenge.data.ornis.example.com"),
        (
            "acme.example.net",
            "_acme-challenge.data.ornis.example.com.acme.example.net",
        ),
    ] {
        let world = World::new();
        world.dns.write(record, "of another program");
        assert_eq!(world.ask(&permit(zone, KEY)), "done");
        assert_eq!(world.dns.records().len(), 1, "the record of the trial is gone");
        assert_eq!(world.ask(&challenge("add-challenge", NAME, VALUE)), "done");
        let own = (record.to_owned(), VALUE.to_owned());
        let others = (record.to_owned(), "of another program".to_owned());
        assert_eq!(world.dns.records(), [own, others.clone()]);
        let there = world.raw(Asker::Ornis, TASK, &challenge("has-challenge", NAME, VALUE));
        assert_eq!(there["is_there"], true);
        assert_eq!(world.ask(&challenge("remove-challenge", NAME, VALUE)), "done");
        assert_eq!((world.dns.records(), world.values()), (vec![others], 0));
    }
}

#[test]
fn net_3_8_and_prc_5_3_case_6g_and_case_20_anything_else_is_refused_and_nothing_is_sent() {
    let world = World::permitted();
    let kept = world.file(PERMISSION_FILE);
    let short = &VALUE[1..];
    for (name, value) in [
        ("www.ornis.example.com", VALUE),
        ("example.com", VALUE),
        ("_acme-challenge.data.ornis.example.com", VALUE),
        ("DATA.ornis.example.com", VALUE),
        ("*.ornis.example.com", VALUE),
        ("", VALUE),
        (NAME, short),
        (NAME, ""),
        (NAME, &format!("{VALUE}a")),
        (NAME, &format!("{short}=")),
        (NAME, &format!("{short}\"")),
        (NAME, &format!("{short}\u{e1}")),
    ] {
        for kind in ["add-challenge", "has-challenge", "remove-challenge"] {
            assert_eq!(
                world.ask(&challenge(kind, name, value)),
                "record",
                "{kind} {name} {value}"
            );
        }
    }
    // Another type of record, another zone and another place are no fields of a request.
    for more in ["type", "zone", "record", "server", "ttl"] {
        let mut request = challenge("add-challenge", NAME, VALUE);
        request[more] = json!("CNAME");
        assert_eq!(world.ask(&request), "invalid", "{more}");
    }
    assert_eq!(
        world.raw(Asker::Updater, TASK, &challenge("add-challenge", NAME, VALUE))["reason"],
        "invalid"
    );
    assert_eq!((world.dns.calls(), world.file(PERMISSION_FILE)), (Vec::new(), kept));
    // What this program did not add is not deleted for whoever asks.
    world.dns.write("_acme-challenge.data.ornis.example.com", VALUE);
    assert_eq!(world.ask(&challenge("remove-challenge", NAME, VALUE)), "done");
    assert_eq!(world.dns.records().len(), 1);
    // And there is an end to what it adds.
    let mut last = String::new();
    for number in 0..30 {
        last = world.ask(&challenge("add-challenge", NAME, &format!("{number:043}")));
    }
    assert_eq!((last.as_str(), world.values()), ("too-many", 20));
}

#[test]
fn net_3_8_case_6g_a_permission_that_the_server_refuses_leaves_the_one_before() {
    let world = World::permitted();
    let kept = world.file(PERMISSION_FILE);
    assert_eq!(world.ask(&permit("acme.example.net", OTHER_KEY)), "dns-refused");
    // One that is accepted and never appears, and one that does not answer.
    world.dns.faults([Some(DnsFault::Pretend)]);
    assert_eq!(world.ask(&permit("acme.example.net", KEY)), "dns-unreachable");
    world.dns.be_silent(true);
    assert_eq!(world.ask(&permit("acme.example.net", KEY)), "dns-unreachable");
    world.dns.be_silent(false);
    let long = format!("{0}.{0}.{0}.{1}.example.com", "a".repeat(63), "b".repeat(10));
    for (change, value, reason) in [
        ("zone", "", "permission"),
        ("zone", "EXAMPLE.com", "permission"),
        ("zone", &long, "record"),
        ("server", "ns1:0", "permission"),
        ("address", "example", "permission"),
        ("key_name", "a b", "permission"),
        ("algorithm", "hmac-md5", "permission"),
        ("key", "c2hvcnQ=", "permission"),
        ("key", "not base64", "permission"),
    ] {
        let mut request = permit("example.com", KEY);
        request["permission"][change] = json!(value);
        assert_eq!(world.ask(&request), reason, "{change} {value}");
    }
    // The key of a trial without an answer stays until the record of that trial is deleted.
    world.helper.sweep();
    assert_eq!(world.file(PERMISSION_FILE), kept);
    assert_eq!(
        (world.dns.records(), world.values()),
        (Vec::new(), 0),
        "no trial leaves a record"
    );
}

#[test]
fn net_3_8_a_permission_is_undone_only_by_its_own_task() {
    let world = World::permitted();
    let undo = |task: &str| world.raw(Asker::Ornis, task, &json!({ "kind": "undo-permit" }))["outcome"].clone();
    world.dns.accept(OTHER_BYTES);
    let second = world.raw(Asker::Ornis, OTHER_TASK, &permit("acme.example.net", OTHER_KEY));
    assert_eq!(second["outcome"], "done");
    assert_eq!((undo(TASK), world.zone()), (json!("done"), json!("acme.example.net")));
    for _ in 0..2 {
        assert_eq!((undo(OTHER_TASK), world.zone()), (json!("done"), json!("example.com")));
    }
    // The first one, undone, leaves none.
    let first = World::permitted();
    let undone = first.raw(Asker::Ornis, TASK, &json!({ "kind": "undo-permit" }));
    assert_eq!(
        (&undone["outcome"], first.zone(), first.file(PERMISSION_FILE)),
        (&json!("done"), Value::Null, None)
    );
    assert_eq!(first.ask(&challenge("add-challenge", NAME, VALUE)), "absent");
}

#[test]
fn net_3_8_the_key_of_before_goes_once_the_new_one_is_used() {
    let world = World::permitted();
    world.dns.accept(OTHER_BYTES);
    assert_eq!(world.ask(&permit("example.com", OTHER_KEY)), "done");
    let has_old = || world.file(PERMISSION_FILE).expect("a file").to_string().contains(KEY);
    assert!(has_old());
    assert_eq!(world.ask(&challenge("add-challenge", NAME, VALUE)), "done");
    assert!(!has_old());
}

#[test]
fn prc_7_13_a_permission_of_a_backup_is_tried_before_it_is_used() {
    let mut world = World::permitted();
    world.start_again();
    world.dns.calls();
    assert_eq!(world.ask(&challenge("add-challenge", NAME, VALUE)), "done");
    let calls = world.dns.calls();
    let trial = "_acme-challenge.ornis.example.com";
    let expected = [
        format!("add {trial}"),
        format!("has {trial}"),
        format!("remove {trial}"),
    ];
    assert_eq!(calls[..3], expected);
    assert_eq!(calls.len(), 4);
    // One whose key was changed meanwhile is not used.
    let mut stolen = World::permitted();
    stolen.dns.accept(OTHER_BYTES);
    stolen.start_again();
    assert_eq!(stolen.ask(&challenge("add-challenge", NAME, VALUE)), "dns-refused");
    assert!(stolen.dns.records().is_empty());
}

#[test]
fn net_3_7_case_6f_and_arc_4_4_no_value_is_left_after_a_cut_at_any_write() {
    let steps = [
        permit("example.com", KEY),
        challenge("add-challenge", NAME, VALUE),
        challenge("remove-challenge", NAME, VALUE),
    ];
    for fault in [
        Fault::Fail,
        Fault::FillAfter(0),
        Fault::CutAfter(0),
        Fault::CutAfter(60),
    ] {
        for call in 0.. {
            assert!(call < 60, "it never ends");
            let mut world = World::new();
            world.disk.fault_at(call, fault);
            for step in &steps {
                world.ask(step);
            }
            let is_reached = world.disk.calls() > call;
            world.start_again();
            let when = format!("{fault:?} at {call}");
            assert_eq!((world.dns.records(), world.values()), (Vec::new(), 0), "{when}");
            // And the same can be asked again.
            for step in &steps {
                assert_eq!(world.ask(step), "done", "{when}");
            }
            assert_eq!(world.dns.records(), [], "{when}");
            if !is_reached {
                break;
            }
        }
    }
}

#[test]
fn net_3_7_and_arc_4_4_no_value_is_left_when_the_server_fails_at_any_call() {
    let faults = [DnsFault::Refuse, DnsFault::Silent, DnsFault::Lost, DnsFault::Pretend];
    for (fault, call) in faults
        .into_iter()
        .flat_map(|fault| (0..5).map(move |call| (fault, call)))
    {
        let world = World::new();
        let before = std::iter::repeat_n(None, call);
        world.dns.faults(before.chain([Some(fault)]));
        world.ask(&permit("example.com", KEY));
        world.ask(&challenge("add-challenge", NAME, VALUE));
        world.ask(&challenge("remove-challenge", NAME, VALUE));
        world.dns.faults([]);
        // The look of every minute finds what an answer that was lost left; with a server that says "deleted" and did
        // not, nobody can know it.
        world.ask(&permit("example.com", KEY));
        world.helper.sweep();
        let is_a_lie = fault == DnsFault::Pretend && [2, 4].contains(&call);
        assert_eq!(world.dns.records().is_empty(), !is_a_lie, "{fault:?} at {call}");
        assert_eq!(world.values(), 0, "{fault:?} at {call}");
    }
}

#[test]
fn net_3_7_the_value_of_an_order_that_goes_on_is_not_swept() {
    let mut world = World::permitted();
    world.ask(&challenge("add-challenge", NAME, VALUE));
    world.helper.sweep();
    assert_eq!(world.dns.records().len(), 1);
    // After a start nobody uses it, until its order adds it again.
    world.start_again();
    assert!(world.dns.records().is_empty());
    // While the server does not answer it is kept in mind.
    world.ask(&challenge("add-challenge", NAME, VALUE));
    world.dns.be_silent(true);
    assert_eq!(
        world.ask(&challenge("remove-challenge", NAME, VALUE)),
        "dns-unreachable"
    );
    world.helper.sweep();
    world.dns.be_silent(false);
    assert_eq!((world.dns.records().len(), world.values()), (1, 1));
    world.helper.sweep();
    assert_eq!((world.dns.records().len(), world.values()), (0, 0));
}

#[test]
fn net_3_8_and_eng_1_15_case_6k_the_key_is_only_in_the_file_of_the_permission() {
    let world = World::permitted();
    let mut said = vec![world.raw(Asker::Ornis, TASK, &permit("example.com", KEY)).to_string()];
    said.push(
        world
            .raw(Asker::Ornis, TASK, &permit("example.com", OTHER_KEY))
            .to_string(),
    );
    for operation in [
        json!({ "kind": "describe-permission" }),
        challenge("add-challenge", NAME, VALUE),
    ] {
        said.push(world.raw(Asker::Ornis, TASK, &operation).to_string());
    }
    // Also in a message that is refused.
    let mut wrong = permit("example.com", KEY);
    wrong["permission"]["more"] = json!(KEY);
    said.push(world.raw(Asker::Ornis, TASK, &wrong).to_string());
    said.extend(world.log.lines().iter().map(|line| line.written()));
    for text in said {
        assert!(!text.contains(&KEY[..20]) && !text.contains(&OTHER_KEY[..20]), "{text}");
    }
    let files = world.disk.files().expect("readable").into_iter();
    let with_it: Vec<String> = files
        .filter(|(name, _)| {
            let bytes = world.disk.read(name).expect("readable").expect("a file");
            String::from_utf8_lossy(&bytes).contains(&KEY[..20])
        })
        .map(|(name, _)| name.as_str().to_owned())
        .collect();
    assert_eq!(with_it, [PERMISSION_FILE]);
    let schema: Value = serde_json::from_str(include_str!("../contract/dns-permission-1.schema.json")).expect("JSON");
    assert!(is_valid(&schema, &world.file(PERMISSION_FILE).expect("a file")));
    let schema: Value = serde_json::from_str(include_str!("../contract/challenges-1.schema.json")).expect("JSON");
    assert!(is_valid(&schema, &world.file(CHALLENGES_FILE).expect("a file")));
}
