//! The lines of the logs of the modules, on their way to a diagnostic report (ADM-2.4): on any text it never panics, and what it leaves
//! has no address, of mail or of a network, nor the name of a person.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::console::Cleaner;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let cleaner = Cleaner::new(vec!["Eva Paz".to_owned(), "tejidos".to_owned()]);
    let cleaned = cleaner.clean(&text);
    let lower = cleaned.to_lowercase();
    assert!(!lower.contains("eva paz") && !lower.contains("tejidos"), "{cleaned}");
    assert!(!cleaned.contains('@') && !cleaned.contains('\n'), "{cleaned}");
    for word in cleaned.split_whitespace() {
        assert!(word.parse::<std::net::IpAddr>().is_err() && word.parse::<std::net::SocketAddr>().is_err(), "{cleaned}");
    }
});
