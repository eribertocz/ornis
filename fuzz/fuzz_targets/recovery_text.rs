//! What a person types or gives as a recovery key (NET-2.9, BKP-2.2): it never panics, a key is never shown, and only a
//! key of the kind of today is one.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_authority::{RecoveryKey, RecoveryRecipient, SealedKey};
use ornis_backup::{Signer, digits};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    if let Ok(key) = RecoveryKey::parse(text) {
        assert_eq!(format!("{key:?}"), "RecoveryKey(..)");
        assert!(text.to_ascii_uppercase().starts_with("AGE-SECRET-KEY-PQ-1"));
        let _shown = key.recipient();
    }
    if RecoveryRecipient::parse(text).is_ok() {
        assert!(text.to_ascii_lowercase().starts_with("age1pq1"));
    }
    let _kept = SealedKey::from_text(text.to_owned());
    // The digits of a key of a file, of a signer and of a signature.
    if let Some(bytes) = digits::read(text) {
        assert_eq!(digits::written(&bytes).as_str(), text.to_ascii_lowercase());
    }
    if let Ok(signer) = Signer::parse(text) {
        assert_eq!(signer.written(), text);
    }
});
