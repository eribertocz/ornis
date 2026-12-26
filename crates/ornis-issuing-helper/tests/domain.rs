//! The permission to write in the domain and the challenge records, asked by an `ornis` that may have been taken over, on
//! a disk and with a server that fail at any call (NET-3.7, NET-3.8, PRC-7.13).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use ornis_clock::{Clock, FixedClock, ManualClock};
use ornis_durable::{Disk, Fault, MemoryLog, SimulatedDisk};
use ornis_issuing_helper::{
    Asker, CHALLENGES_FILE, Checked, DnsError, DnsFault, DnsServer, Domain, Helper, Kept, PERMISSION_FILE, SimulatedDns,
};
use ornis_random::SystemRandomness;
use schema::is_valid;
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TASK: &str = "000102030405060708090a0b0c0d0e0f";
const OTHER_TASK: &str = "0f0e0d0c0b0a09080706050403020100";
const NAME: &str = "data.ornis.example.com";
const VALUE: &str = "LPJNul-wow4m6DsqxbninhsWHlwfp0JecwQzYpOLmCQ";
/// Two invented keys, in base64 and as they are.
const KEY: &str = "YW4gaW52ZW50ZWQga2V5IG9mIHRoZSB0ZXN0cywgMzI=";
const KEY_BYTES: &[u8] = b"an invented key of the tests, 32";
const OTHER_KEY: &str = "YW5vdGhlciBrZXkgb2YgdGhlIHRlc3RzLCBub3QgaXQ=";
const OTHER_BYTES: &[u8] = b"another key of the tests, not it";

struct World {
    disk: SimulatedDisk,
    dns: SimulatedDns,
    log: MemoryLog,
    helper: Helper,
}

fn helper(disk: &SimulatedDisk, dns: &SimulatedDns, log: &MemoryLog) -> Helper {
    helper_with(disk, Arc::new(dns.clone()), log)
}

fn helper_with(disk: &SimulatedDisk, dns: Arc<dyn DnsServer>, log: &MemoryLog) -> Helper {
    helper_at(
        &ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now()),
        disk,
        dns,
        log,
    )
}

fn helper_at(clock: &ManualClock, disk: &SimulatedDisk, dns: Arc<dyn DnsServer>, log: &MemoryLog) -> Helper {
    let kept = Kept::new(Arc::new(disk.clone()));
    let clock = Arc::new(clock.clone());
    let domain = Domain::new(kept.clone(), dns, Arc::new(SystemRandomness), clock.clone());
    Helper::new(kept, domain.waiting(Duration::ZERO), clock, Arc::new(log.clone()))
}

fn permission(zone: &str, key: &str) -> Value {
    json!({ "server": "ns1.example.com:53", "zone": zone, "address": "ornis.example.com",
            "key_name": "ornis-key", "algorithm": "hmac-sha256", "key": key })
}

fn permit(zone: &str, key: &str) -> Value {
    json!({ "kind": "permit", "permission": permission(zone, key) })
}

fn challenge(kind: &str, name: &str, value: &str) -> Value {
    json!({ "kind": kind, "name": name, "value": value })
}

impl World {
    fn new() -> Self {
        let (disk, dns, log) = (SimulatedDisk::new(), SimulatedDns::default(), MemoryLog::default());
        dns.accept(KEY_BYTES);
        let helper = helper(&disk, &dns, &log);
        Self { disk, dns, log, helper }
    }

    /// One with the permission of the zone `example.com`.
    fn permitted() -> Self {
        let world = Self::new();
        assert_eq!(world.ask(&permit("example.com", KEY)), "done");
        world.dns.calls();
        world
    }

    /// Start the program again, as after a cut.
    fn start_again(&mut self) {
        self.disk.work_again();
        self.disk.make_room();
        self.disk.start_again();
        self.helper = helper(&self.disk, &self.dns, &self.log);
        assert_eq!(self.helper.start(), Ok(()));
        self.helper.sweep();
    }

    fn raw(&self, asker: Asker, task: &str, operation: &Value) -> Value {
        let message = json!({ "version": 1, "task": task, "operation": operation }).to_string();
        serde_json::from_slice(&self.helper.answer(asker, message.as_bytes())).expect("JSON")
    }

    /// How `operation` ended: "done", or why not.
    fn ask(&self, operation: &Value) -> String {
        let answer = self.raw(Asker::Ornis, TASK, operation);
        let word = if answer["outcome"] == "done" {
            &answer["outcome"]
        } else {
            &answer["reason"]
        };
        word.as_str().expect("a word").to_owned()
    }

    fn file(&self, name: &str) -> Option<Value> {
        let name = ornis_durable::FileName::new(name).expect("a name");
        let bytes = self.disk.read(&name).expect("readable")?;
        Some(serde_json::from_slice(&bytes).expect("JSON"))
    }

    /// The zone of the permission that is told.
    fn zone(&self) -> Value {
        self.raw(Asker::Ornis, TASK, &json!({ "kind": "describe-permission" }))["permission"]["zone"].clone()
    }

    fn values(&self) -> usize {
        let file = self.file(CHALLENGES_FILE);
        file.map_or(0, |file| file["values"].as_array().expect("a list").len())
    }
}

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

/// Two servers: one record that is in the first is not in the second.
struct Both {
    first: SimulatedDns,
    second: SimulatedDns,
}

impl Both {
    fn of(&self, permission: &Checked) -> &SimulatedDns {
        let is_first = permission.server.to_string() == "ns1.example.com:53";
        if is_first { &self.first } else { &self.second }
    }
}

impl DnsServer for Both {
    fn add(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError> {
        self.of(permission).add(permission, record, value)
    }

    fn has(&self, permission: &Checked, record: &str, value: &str) -> Result<bool, DnsError> {
        self.of(permission).has(permission, record, value)
    }

    fn remove(&self, permission: &Checked, record: &str, value: &str) -> Result<(), DnsError> {
        self.of(permission).remove(permission, record, value)
    }
}

#[test]
fn net_3_7_3_a_value_is_deleted_from_the_server_that_has_it_also_after_another_permission() {
    let mut world = World::permitted();
    let second = SimulatedDns::default();
    let both = || {
        Arc::new(Both {
            first: world.dns.clone(),
            second: second.clone(),
        })
    };
    let helpers = [
        helper_with(&world.disk, both(), &world.log),
        helper_with(&world.disk, both(), &world.log),
    ];
    let [helper, after] = helpers;
    world.helper = helper;
    assert_eq!(world.ask(&challenge("add-challenge", NAME, VALUE)), "done");
    // The first server does not answer while the administrator gives another one, of the same zone, which is used.
    world.dns.be_silent(true);
    let mut permission = permit("example.com", OTHER_KEY);
    permission["permission"]["server"] = json!("ns2.example.com:53");
    assert_eq!(world.ask(&permission), "done");
    let other = "0".repeat(43);
    assert_eq!(world.ask(&challenge("add-challenge", NAME, &other)), "done");
    world.helper.sweep();
    assert_eq!(
        (world.dns.records().len(), world.values()),
        (1, 2),
        "it is not forgotten"
    );
    // Also after a new start; and once that server answers, the value and the key that deletes it are gone.
    world.helper = after;
    world.helper.sweep();
    assert_eq!(world.values(), 1, "nobody uses that of the second any longer");
    assert_eq!(world.ask(&challenge("add-challenge", NAME, &other)), "done");
    let has_old = |world: &World| world.file(PERMISSION_FILE).expect("a file").to_string().contains(KEY);
    assert!(has_old(&world));
    world.dns.be_silent(false);
    world.helper.sweep();
    assert_eq!((world.dns.records().len(), world.values()), (0, 1));
    assert_eq!(second.records().len(), 1);
    assert!(!has_old(&world));
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// An installation whose first server has a value and never answers again, with its clock and its second server.
fn left_behind() -> (World, ManualClock, SimulatedDns) {
    let mut world = World::permitted();
    let (clock, second) = (
        ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now()),
        SimulatedDns::default(),
    );
    let both = Both {
        first: world.dns.clone(),
        second: second.clone(),
    };
    world.helper = helper_at(&clock, &world.disk, Arc::new(both), &world.log);
    for number in 0..16 {
        let value = format!("{number:043}");
        assert_eq!(world.ask(&challenge("add-challenge", NAME, &value)), "done");
    }
    world.dns.be_silent(true);
    world.dns.calls();
    (world, clock, second)
}

/// The permission of the server `server`, of the same zone, with the other key.
fn permit_at(server: &str) -> Value {
    let mut permission = permit("example.com", OTHER_KEY);
    permission["permission"]["server"] = json!(server);
    permission
}

#[test]
fn net_3_7_case_6n_a_server_that_never_answers_again_stops_nothing_and_is_given_up_after_7_days() {
    let (world, clock, second) = left_behind();
    assert_eq!(world.ask(&permit_at("ns2.example.com:53")), "done");
    assert_eq!(
        world.dns.calls().len(),
        1,
        "it is waited for once, and not for each value"
    );
    for number in 100..130 {
        let value = format!("{number:043}");
        for kind in ["add-challenge", "remove-challenge"] {
            assert_eq!(world.ask(&challenge(kind, NAME, &value)), "done", "{kind} {number}");
        }
    }
    let has_old = || world.file(PERMISSION_FILE).expect("a file").to_string().contains(KEY);
    clock.advance(DAY * 7 - Duration::from_secs(1));
    world.helper.sweep();
    assert_eq!((world.values(), has_old()), (16, true), "the 7 days have not passed");
    clock.advance(DAY);
    world.helper.sweep();
    assert_eq!((world.values(), has_old()), (0, false));
    assert_eq!(second.records(), []);
}

#[test]
fn net_3_7_3_an_instant_in_the_future_is_that_of_a_clock_that_was_wrong() {
    let (world, clock, _) = left_behind();
    let right = clock.now();
    assert_eq!(world.ask(&permit_at("ns2.example.com:53")), "done");
    clock.move_system_clock(right - DAY * 90);
    world.helper.sweep();
    assert_eq!(world.values(), 16);
    clock.advance(DAY * 7);
    world.helper.sweep();
    assert_eq!(world.values(), 0, "its time began when it was seen");
}

#[test]
fn net_3_8_the_key_of_a_trial_that_was_refused_goes_whatever_another_server_does() {
    let (world, _, second) = left_behind();
    assert_eq!(world.ask(&permit_at("ns2.example.com:53")), "done");
    second.accept(KEY_BYTES);
    let tried = |world: &World| world.file(PERMISSION_FILE).expect("a file")["trying"].clone();
    assert_eq!(world.ask(&permit_at("ns3.example.com:53")), "dns-refused");
    assert_eq!((tried(&world), world.values()), (Value::Null, 16));
    // One without an answer keeps its key only until its own record is deleted.
    second.accept(OTHER_BYTES);
    second.be_silent(true);
    assert_eq!(world.ask(&permit_at("ns3.example.com:53")), "dns-unreachable");
    assert_ne!(tried(&world), Value::Null);
    second.be_silent(false);
    world.helper.sweep();
    assert_eq!((tried(&world), world.values()), (Value::Null, 16));
}

/// A server that answers nothing until the test ends.
struct Late(Mutex<Receiver<()>>);

impl DnsServer for Late {
    fn add(&self, _: &Checked, _: &str, _: &str) -> Result<(), DnsError> {
        let _ended = self.0.lock().expect("no panic").recv();
        Err(DnsError::Unreachable)
    }

    fn has(&self, _: &Checked, _: &str, _: &str) -> Result<bool, DnsError> {
        Err(DnsError::Unreachable)
    }

    fn remove(&self, _: &Checked, _: &str, _: &str) -> Result<(), DnsError> {
        Err(DnsError::Unreachable)
    }
}

#[test]
fn net_2_7_a_dns_server_that_answers_late_delays_no_leaf() {
    let (end, wait) = channel();
    let (disk, log) = (SimulatedDisk::new(), MemoryLog::default());
    let helper = Arc::new(helper_with(&disk, Arc::new(Late(Mutex::new(wait))), &log));
    let ask = |asker, operation: Value| {
        let helper = helper.clone();
        let (answered, answer) = channel();
        std::thread::spawn(move || {
            let message = json!({ "version": 1, "task": TASK, "operation": operation }).to_string();
            let _sent = answered.send(helper.answer(asker, message.as_bytes()));
        });
        answer
    };
    let permitted = ask(Asker::Ornis, permit("example.com", KEY));
    // It has the domain once it wrote down what it tries.
    let is_trying = || {
        let name = ornis_durable::FileName::new(CHALLENGES_FILE).expect("a name");
        disk.read(&name).expect("readable").is_some()
    };
    while !is_trying() {
        std::thread::sleep(Duration::from_millis(1));
    }
    let leaf = ask(Asker::Updater, json!({ "kind": "sign", "request": "none" }));
    let leaf = leaf.recv_timeout(Duration::from_secs(20));
    assert!(leaf.is_ok(), "the leaf waits for the domain");
    drop(end);
    assert!(permitted.recv().is_ok());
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
