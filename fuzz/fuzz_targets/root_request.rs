//! A request to port 80, which any device of the network sends (NET-4.5): it never panics, and only a request that
//! reads `/root` receives the certificate, and one that reads `/guide` its page.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::network::root_file::{GUIDE_PATH, Reply, reply_to};

/// Whether `data` begins as a request that reads `path`.
fn reads(data: &[u8], path: &str, is_head: bool) -> bool {
    let start = format!("{} {path}", if is_head { "HEAD" } else { "GET" });
    data.starts_with(start.as_bytes()) && matches!(data.get(start.len()), Some(b' ' | b'?'))
}

fuzz_target!(|data: &[u8]| {
    match reply_to(data) {
        Reply::Root { is_head } => assert!(reads(data, "/root", is_head)),
        Reply::Guide { is_head, .. } => assert!(reads(data, GUIDE_PATH, is_head)),
        Reply::NotFound | Reply::NotAllowed | Reply::Malformed => {}
    }
});
