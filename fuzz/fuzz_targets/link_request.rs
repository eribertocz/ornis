//! What the page of a one-time link receives (IDP-8.1, IDP-8.2), on any bytes: it never panics, and no text but the
//! link opens anything.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_clock::ManualClock;
use ornis_durable::SimulatedDisk;
use ornis_one_time_link::{Links, Purpose, posted};
use ornis_random::CountingRandomness;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

fuzz_target!(|data: &[u8]| {
    let query = String::from_utf8_lossy(data);
    assert!(posted("POST", Some(&query), data).is_err() && posted("GET", None, data).is_err());
    let Ok(link) = posted("POST", None, data) else { return };
    let clock = Arc::new(ManualClock::at(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    ));
    let randomness = Arc::new(CountingRandomness::starting_at(0));
    let disk = Arc::new(SimulatedDisk::new());
    let mut links = Links::open(disk, clock.clone(), clock, randomness).expect("a folder in memory");
    let made = links.make(Purpose::Invitation, Some("a")).expect("made");
    let used = links.redeem(&link, IpAddr::V4(Ipv4Addr::LOCALHOST));
    assert!(used.is_err() || link.as_str() == made.expose());
});
