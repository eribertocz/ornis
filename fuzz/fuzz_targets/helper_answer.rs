//! The answer of the issuing helper that the updater reads (PRC-5.2, PRC-5.7): it never panics, and what it says of a
//! failure reaches the log only as one plain word.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_updater::{HelperAnswer, Refusal};

fuzz_target!(|data: &[u8]| {
    if let Err(Refusal::NotSigned(reason)) = HelperAnswer::read(data) {
        assert!(reason.len() <= 40 && reason.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-'));
    }
});
