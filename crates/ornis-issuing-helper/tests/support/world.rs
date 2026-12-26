//! An issuing helper on a disk and with a DNS server in memory, and what `ornis` asks of it.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::{Clock, FixedClock, ManualClock};
use ornis_durable::{Disk, MemoryLog, SimulatedDisk};
use ornis_issuing_helper::{Asker, CHALLENGES_FILE, DnsServer, Domain, Helper, Kept, SimulatedDns};
use ornis_random::SystemRandomness;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

pub const TASK: &str = "000102030405060708090a0b0c0d0e0f";
pub const OTHER_TASK: &str = "0f0e0d0c0b0a09080706050403020100";
pub const NAME: &str = "data.ornis.example.com";
pub const VALUE: &str = "LPJNul-wow4m6DsqxbninhsWHlwfp0JecwQzYpOLmCQ";
/// Two invented keys, in base64 and as they are.
pub const KEY: &str = "YW4gaW52ZW50ZWQga2V5IG9mIHRoZSB0ZXN0cywgMzI=";
pub const KEY_BYTES: &[u8] = b"an invented key of the tests, 32";
pub const OTHER_KEY: &str = "YW5vdGhlciBrZXkgb2YgdGhlIHRlc3RzLCBub3QgaXQ=";
pub const OTHER_BYTES: &[u8] = b"another key of the tests, not it";

pub struct World {
    pub disk: SimulatedDisk,
    pub dns: SimulatedDns,
    pub log: MemoryLog,
    pub helper: Helper,
}

pub fn helper(disk: &SimulatedDisk, dns: &SimulatedDns, log: &MemoryLog) -> Helper {
    helper_with(disk, Arc::new(dns.clone()), log)
}

pub fn helper_with(disk: &SimulatedDisk, dns: Arc<dyn DnsServer>, log: &MemoryLog) -> Helper {
    helper_at(
        &ManualClock::at(FixedClock::at_unix_seconds(1_800_000_000).now()),
        disk,
        dns,
        log,
    )
}

pub fn helper_at(clock: &ManualClock, disk: &SimulatedDisk, dns: Arc<dyn DnsServer>, log: &MemoryLog) -> Helper {
    let kept = Kept::new(Arc::new(disk.clone()));
    let clock = Arc::new(clock.clone());
    let domain = Domain::new(kept.clone(), dns, Arc::new(SystemRandomness), clock.clone());
    Helper::new(kept, domain.waiting(Duration::ZERO), clock, Arc::new(log.clone()))
}

pub fn permission(zone: &str, key: &str) -> Value {
    json!({ "server": "ns1.example.com:53", "zone": zone, "address": "ornis.example.com",
            "key_name": "ornis-key", "algorithm": "hmac-sha256", "key": key })
}

pub fn permit(zone: &str, key: &str) -> Value {
    json!({ "kind": "permit", "permission": permission(zone, key) })
}

pub fn challenge(kind: &str, name: &str, value: &str) -> Value {
    json!({ "kind": kind, "name": name, "value": value })
}

impl World {
    pub fn new() -> Self {
        let (disk, dns, log) = (SimulatedDisk::new(), SimulatedDns::default(), MemoryLog::default());
        dns.accept(KEY_BYTES);
        let helper = helper(&disk, &dns, &log);
        Self { disk, dns, log, helper }
    }

    /// One with the permission of the zone `example.com`.
    pub fn permitted() -> Self {
        let world = Self::new();
        assert_eq!(world.ask(&permit("example.com", KEY)), "done");
        world.dns.calls();
        world
    }

    /// Start the program again, as after a cut.
    pub fn start_again(&mut self) {
        self.disk.work_again();
        self.disk.make_room();
        self.disk.start_again();
        self.helper = helper(&self.disk, &self.dns, &self.log);
        assert_eq!(self.helper.start(), Ok(()));
        self.helper.sweep();
    }

    pub fn raw(&self, asker: Asker, task: &str, operation: &Value) -> Value {
        let message = json!({ "version": 1, "task": task, "operation": operation }).to_string();
        serde_json::from_slice(&self.helper.answer(asker, message.as_bytes())).expect("JSON")
    }

    /// How `operation` ended: "done", or why not.
    pub fn ask(&self, operation: &Value) -> String {
        let answer = self.raw(Asker::Ornis, TASK, operation);
        let word = if answer["outcome"] == "done" {
            &answer["outcome"]
        } else {
            &answer["reason"]
        };
        word.as_str().expect("a word").to_owned()
    }

    pub fn file(&self, name: &str) -> Option<Value> {
        let name = ornis_durable::FileName::new(name).expect("a name");
        let bytes = self.disk.read(&name).expect("readable")?;
        Some(serde_json::from_slice(&bytes).expect("JSON"))
    }

    /// The zone of the permission that is told.
    pub fn zone(&self) -> Value {
        self.raw(Asker::Ornis, TASK, &json!({ "kind": "describe-permission" }))["permission"]["zone"].clone()
    }

    pub fn values(&self) -> usize {
        let file = self.file(CHALLENGES_FILE);
        file.map_or(0, |file| file["values"].as_array().expect("a list").len())
    }
}
