//! The other ends of the local calls of `ornis`, invented, and its configurations.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis::network::address::Address;
use ornis_authority::{AuthorityLifetimes, Certificate, create_authority};
use ornis_clock::{Clock, FixedClock, ManualClock, instant};
use ornis_configuration::Configuration;
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_names::InstallationName;
use ornis_random::TaskIdentifier;
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);
pub const OWN: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 20);

pub fn task() -> TaskIdentifier {
    TaskIdentifier::parse("000102030405060708090a0b0c0d0e0f").expect("an identifier")
}

pub fn now() -> SystemTime {
    FixedClock::at_unix_seconds(1_800_000_000).now()
}

pub fn installation() -> InstallationName {
    InstallationName::parse("tejidos").expect("a name")
}

/// The configuration with `text`.
pub fn address_of(text: &str) -> Option<Address> {
    Address::of(&Configuration::parse(text.as_bytes()).expect("a configuration"))
}

pub const FOR_OTHERS: &str = "installation.name = \"tejidos\"\ninstallation.devices = \"other_devices\"\n";
pub const FOR_ITSELF: &str = "installation.name = \"tejidos\"\ninstallation.devices = \"this_computer\"\n";

type Answers = dyn Fn(&Value) -> Result<Value, CallError> + Send + Sync;

/// The other end of a local call, which keeps what it is asked.
pub struct Heard {
    pub messages: Mutex<Vec<Value>>,
    answers: Box<Answers>,
}

impl Heard {
    pub fn new(answers: impl Fn(&Value) -> Result<Value, CallError> + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            messages: Mutex::default(),
            answers: Box::new(answers),
        })
    }

    /// The operations that were asked since the last time.
    pub fn operations(&self) -> Vec<Value> {
        let messages = std::mem::take(&mut *self.messages.lock().expect("no panic"));
        messages
            .into_iter()
            .map(|message| message["operation"].clone())
            .collect()
    }
}

impl Caller for Heard {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        self.messages.lock().expect("no panic").push(message.clone());
        (self.answers)(&message["operation"]).map(|answer| answer.to_string().into_bytes())
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.call(message)
    }
}

pub fn root_of(installation: &InstallationName) -> Certificate {
    let clock = FixedClock::at_unix_seconds(1_800_000_000);
    let made = create_authority(installation, AuthorityLifetimes::INSTALLATION, &clock);
    made.expect("made").root
}

/// An issuing helper whose authority has the root `root`.
pub fn helper(root: &Certificate) -> Arc<Heard> {
    let authority = json!({"installation": "tejidos", "root": root.pem(), "sealed": null});
    let answer = json!({"version": 1, "outcome": "done", "reason": null, "authority": authority, "chain": null});
    Heard::new(move |_| Ok(answer.clone()))
}

/// An updater that does everything and gives leaves of 30 days from the time of `clock`.
pub fn updater(clock: &ManualClock) -> Arc<Heard> {
    let clock = clock.clone();
    Heard::new(move |operation| {
        let is_leaf = operation["secret"]["kind"] == "leaf";
        let (from, until) = (instant::written(clock.now()), instant::written(clock.now() + 30 * DAY));
        let certificate = is_leaf.then(|| json!({"from": from, "until": until}));
        Ok(
            json!({"version": 1, "outcome": "done", "reason": null, "code": null, "address": null, "certificate": certificate, "refused_by_others": null}),
        )
    })
}
