//! What anybody of the network sends to the page of a pause (NET-4.7), in parts of any size: it never panics, it reads no more
//! than its limit, and the size of the parts changes nothing.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_pause_page::{Asked, LONGEST_HEAD, Reading};

/// What is asked by `data`, whose first byte says in which parts the rest comes, and in how many bytes.
fn asked(data: &[u8], size: usize) -> Option<Asked> {
    let mut reading = Reading::default();
    data.chunks(size).find_map(|part| reading.read(part))
}

fuzz_target!(|data: &[u8]| {
    let Some((size, data)) = data.split_first() else { return };
    let whole = asked(data, LONGEST_HEAD);
    assert_eq!(asked(data, usize::from(*size) + 1), whole);
    let end = data.windows(4).position(|end| end == b"\r\n\r\n").map(|end| end + 4);
    assert_eq!(whole.is_some(), end.is_some() || data.len() >= LONGEST_HEAD);
    assert_eq!(whole == Some(Asked::Head), whole.is_some() && data.starts_with(b"HEAD "));
});
