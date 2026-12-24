//! The `hosts` file of the system, where other programs and persons write (NET-2.10): the names of Ornis are added and
//! removed, and every other byte stays.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_names::{InstallationName, hosts_lines, with_names, without_lines};

fuzz_target!(|data: &[u8]| {
    let Ok(office) = InstallationName::parse("office") else {
        return;
    };
    let lines = hosts_lines(&office);
    // A file that already has them, from an earlier write, is another case.
    if data.windows(6).any(|part| part.eq_ignore_ascii_case(b"office")) || data.windows(5).any(|part| part == b"Ornis")
    {
        let _refused_or_written = with_names(data, &office, &lines);
        return;
    }
    let written = with_names(data, &office, &[]).expect("no other line gives the names");
    assert_eq!(with_names(&written, &office, &lines).as_deref(), Ok(written.as_slice()));
    assert_eq!(without_lines(&written, &lines), data);
});
