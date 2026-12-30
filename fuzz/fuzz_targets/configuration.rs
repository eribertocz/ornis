//! The parser of `ornis.toml` and of the answers file (CFG-1.1), on any bytes: it never panics,
//! and it names each wrong key once, in byte order, with a line of the file and what to write there (CFG-1.5).
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_configuration::{Configuration, ConfigurationError, Problem, restored};

/// The configuration of a backup and that of now, as a restore joins them (BKP-5.11): the parts of this computer are those of now,
/// and the same again changes nothing.
fn join(backup: &[u8], now: &[u8]) {
    let Ok(joined) = restored(backup, now) else { return };
    let read = |bytes: &[u8]| Configuration::parse(bytes).expect("a configuration");
    let (joined_one, now_one) = (read(&joined), read(now));
    assert_eq!(joined_one.address, now_one.address);
    assert_eq!(joined_one.backup, now_one.backup);
    assert_eq!(restored(&joined, now).expect("joined"), joined);
}

fuzz_target!(|data: &[u8]| {
    if let Some(cut) = data.windows(4).position(|four| four == b"\n%%\n") {
        join(&data[..=cut], &data[cut + 4..]);
    }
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
