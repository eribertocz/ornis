//! A request to port 80, which any device of the network sends (NET-4.5): it never panics, and only a request that
//! reads `/root` receives the certificate.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::network::root_file::{Reply, reply_to};

fuzz_target!(|data: &[u8]| {
    if let Reply::Root { is_head } = reply_to(data) {
        let start: &[u8] = if is_head { b"HEAD /root" } else { b"GET /root" };
        assert!(data.starts_with(start));
        assert!(matches!(data[start.len()], b' ' | b'?'));
    }
});
