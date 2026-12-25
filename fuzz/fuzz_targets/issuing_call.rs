//! The two calls of the issuing helper, whose callers it never trusts (PRC-5.3): a request belongs to one of them only,
//! and neither a recovery key nor that of the domain is ever shown.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_issuing_helper::{Ask, Asker, parse};

fuzz_target!(|data: &[u8]| {
    let (of_ornis, of_updater) = (parse(Asker::Ornis, data), parse(Asker::Updater, data));
    if let Some(request) = &of_updater {
        assert!(matches!(request.operation, Ask::Sign { .. } | Ask::Describe {}));
        // Only the question for the root is of both.
        assert!(of_ornis.is_none() || matches!(request.operation, Ask::Describe {}));
    }
    if let Some(request) = of_ornis {
        assert!(!matches!(request.operation, Ask::Sign { .. }));
        if let Ask::SealAgain { recovery, .. } | Ask::RenewIntermediate { recovery } = &request.operation {
            assert_eq!(format!("{recovery:?}"), "Typed");
        }
        if let Ask::Permit { permission } = &request.operation {
            // Neither the key of the domain: its form is checked before it is used.
            let shown = format!("{permission:?}");
            let key = permission.key.text();
            assert!(key.len() < 16 || !shown.contains(key));
            let _checked = permission.checked();
        }
    }
});
