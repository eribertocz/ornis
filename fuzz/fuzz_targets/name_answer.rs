//! An answer of multicast DNS, which any device of the network sends (NET-2.1): it never panics, and only a
//! message that is an answer gives an address.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_names::answered_addresses;

fuzz_target!(|data: &[u8]| {
    let found = answered_addresses(data, "office-id.local");
    if !found.is_empty() {
        // The bit of an answer, and a record of four bytes for each address.
        assert!(data.len() > 12 && data[2] & 0x80 != 0);
        assert!(found.len() * 4 < data.len());
    }
});
