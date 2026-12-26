//! The answer of a DNS server, on any bytes (NET-3.7): the helper that reads it, and has the key of the domain, never
//! panics.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_issuing_helper::reads_an_answer;

fuzz_target!(|data: &[u8]| {
    let _has_value = reads_an_answer(data);
});
