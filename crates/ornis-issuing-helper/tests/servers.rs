//! The values of a DNS server that changes, answers late or never answers again (NET-3.7, NET-3.8).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/world.rs"]
mod world;

use ornis_clock::{Clock, FixedClock, ManualClock};
use ornis_durable::{Disk, MemoryLog, SimulatedDisk};
use ornis_issuing_helper::{Asker, CHALLENGES_FILE, Checked, DnsError, DnsServer, PERMISSION_FILE, SimulatedDns};
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use world::{
    KEY, KEY_BYTES, NAME, OTHER_BYTES, OTHER_KEY, TASK, VALUE, World, challenge, helper_at, helper_with, permit,
};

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
        // The five services at once.
        for kind in ["add-challenge", "remove-challenge"] {
            for service in 0..5 {
                let value = format!("{number}{service:040}");
                assert_eq!(world.ask(&challenge(kind, NAME, &value)), "done", "{kind} {number}");
            }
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
