//! The table of the mounts of Linux, whose places any disk names (BKP-1.8): it never panics, and each disk is offered once.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::disks::places_of;

fuzz_target!(|table: &str| {
    let places = places_of(table);
    assert!(places.len() <= table.lines().count());
    for place in places {
        let place = place.to_str().expect("text");
        assert!(table.contains(place) && !place.contains(['\\', ' ', '\n']));
    }
});
