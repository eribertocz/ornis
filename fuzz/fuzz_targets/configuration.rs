//! The parser of `ornis.toml` and of the answers file (CFG-1.1), on any bytes: it never panics,
//! and it names each wrong key once, in byte order, with a line of the file and what to write there (CFG-1.5).
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_configuration::{Configuration, ConfigurationError, Problem};

fuzz_target!(|data: &[u8]| {
    let is_a_line = |line: usize| line >= 1 && line <= data.iter().filter(|byte| **byte == b'\n').count() + 1;
    match Configuration::parse(data) {
        Ok(_) => {}
        Err(ConfigurationError::Keys(problems)) => {
            assert!(!problems.is_empty());
            for problem in &problems {
                let (Problem::KeyUnknown {
                    line, keys: written, ..
                }
                | Problem::ValueInvalid {
                    line, forms: written, ..
                }) = problem;
                assert!(is_a_line(*line) && !written.is_empty());
            }
            assert!(problems.windows(2).all(|pair| pair[0].key() < pair[1].key()));
        }
        Err(ConfigurationError::Format { line }) => {
            assert!(is_a_line(line));
        }
        Err(ConfigurationError::Unreadable) => unreachable!("the bytes were read"),
    }
});
