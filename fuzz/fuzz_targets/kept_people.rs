//! The documents that `ornis` keeps of the people (ARC-2.5), on any bytes: `people.json`, `links.json` and the settings
//! of the provider. What is read is written again as the same.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_access::People;
use ornis_clock::ManualClock;
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_module::ProviderSettings;
use ornis_one_time_link::{LINKS_FILE, Links};
use ornis_random::CountingRandomness;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

fuzz_target!(|data: &[u8]| {
    if let Ok(people) = serde_json::from_slice::<People>(data) {
        let written = serde_json::to_vec(&people).expect("JSON");
        assert_eq!(serde_json::from_slice::<People>(&written).expect("read again"), people);
        let _administrators = people.present().filter(|person| person.group().is_some()).count();
    }
    if let Ok(settings) = serde_json::from_slice::<ProviderSettings>(data) {
        let written = serde_json::to_vec(&settings).expect("JSON");
        assert_eq!(
            serde_json::from_slice::<ProviderSettings>(&written).expect("read again"),
            settings
        );
    }
    let disk = SimulatedDisk::new();
    let name = FileName::new(LINKS_FILE).expect("a name");
    disk.write(&name, data).expect("written");
    let clock = Arc::new(ManualClock::at(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
    ));
    let randomness = Arc::new(CountingRandomness::starting_at(0));
    if let Ok(mut links) = Links::open(Arc::new(disk), clock.clone(), clock, randomness) {
        let _ended = links.look();
        assert!(
            links
                .all()
                .iter()
                .all(|link| !link.is_alive() || link.expires >= SystemTime::UNIX_EPOCH)
        );
    }
});
