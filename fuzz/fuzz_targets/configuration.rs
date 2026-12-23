//! The parser of `ornis.toml` and of the answers file (CFG-1.1), on any bytes: it never panics,
//! and it names each wrong key once, in byte order.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_configuration::{Configuration, ConfigurationError};

fuzz_target!(|data: &[u8]| {
    match Configuration::parse(data) {
        Ok(_) => {}
        Err(ConfigurationError::Keys(problems)) => {
            assert!(!problems.is_empty());
            assert!(problems.windows(2).all(|pair| pair[0].key() < pair[1].key()));
        }
        Err(ConfigurationError::Format { line }) => {
            assert!(line >= 1 && line <= data.iter().filter(|byte| **byte == b'\n').count() + 1);
        }
        Err(ConfigurationError::Unreadable) => unreachable!("the bytes were read"),
    }
});
