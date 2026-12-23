//! The answer of a proxy (CFG-3.2), on any bytes: it never panics, and only a status from 200 to
//! 299 of HTTP/1 opens the connection.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_outbound::proxy_accepts;

fuzz_target!(|data: &[u8]| {
    if proxy_accepts(data) {
        assert!(data.starts_with(b"HTTP/1.1 2") || data.starts_with(b"HTTP/1.0 2"));
    }
});
