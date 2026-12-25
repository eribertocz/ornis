//! The answer of the issuing helper that `ornis` reads (ARC-1.3): it never panics, and only one that says which it is
//! gives an authority.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::network::issuing_call::{IssuingError, read};

fuzz_target!(|data: &[u8]| {
    match read(data) {
        Ok(_) => {
            // No other program reads it another way.
            let answer: serde_json::Value = serde_json::from_slice(data).expect("JSON");
            assert!(answer["version"] == 1 && answer["outcome"] == "done" && answer["reason"].is_null());
        }
        Err(IssuingError::Answer | IssuingError::Refused(_)) => {}
        Err(IssuingError::Call(_)) => unreachable!("nothing was called"),
    }
});
