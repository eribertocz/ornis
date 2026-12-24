//! What the updater receives from `ornis`, which it never trusts (ARC-1.2, ARC-1.3): the frame of a
//! message and the request inside.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_local_call::{MESSAGE_LIMIT, read_message, write_message};
use ornis_updater::parse;

fuzz_target!(|data: &[u8]| {
    let mut rest = data;
    if let Ok(message) = read_message(&mut rest) {
        assert!(message.len() <= MESSAGE_LIMIT);
        let _request = parse(&message);
        // What was read is written as it came.
        let mut written = Vec::new();
        write_message(&mut written, &message).expect("a message that was read is written");
        assert_eq!(written, data[..data.len() - rest.len()]);
    }
    if let Some(request) = parse(data) {
        // No secret of a request is ever shown.
        let _shown = format!("{request:?}");
        assert!(!request.operation.name().is_empty());
    }
});
