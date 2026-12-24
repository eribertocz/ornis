//! The two calls of the issuing helper, whose callers it never trusts (PRC-5.3): a request belongs to one of them only,
//! and a recovery key inside is never shown.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_issuing_helper::{Ask, Asker, parse};

fuzz_target!(|data: &[u8]| {
    let (of_ornis, of_updater) = (parse(Asker::Ornis, data), parse(Asker::Updater, data));
    assert!(of_ornis.is_none() || of_updater.is_none());
    if let Some(request) = of_updater {
        assert!(matches!(request.operation, Ask::Sign { .. }));
    }
    if let Some(request) = of_ornis {
        assert!(!matches!(request.operation, Ask::Sign { .. }));
        if let Ask::SealAgain { recovery, .. } | Ask::RenewIntermediate { recovery } = &request.operation {
            assert_eq!(format!("{recovery:?}"), "Typed");
        }
    }
});
