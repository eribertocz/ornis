//! A message to the backup helper, and an answer that it reads of the issuing helper (ARC-1.3): any bytes are a request of
//! its list or nothing, and the recovery key in one is never shown.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_backup_helper::{Ask, Authority, parse};

fuzz_target!(|data: &[u8]| {
    let _none_or_read = Authority::read(data);
    let Some(request) = parse(data) else { return };
    if let Ask::Check { recovery: Some(typed) }
    | Ask::Open { recovery: Some(typed) }
    | Ask::CheckRestore {
        recovery: Some(typed), ..
    }
    | Ask::MakeRecoveryKey { recovery: Some(typed) } = &request.operation
    {
        assert!(!typed.text().contains(' '));
        assert!(format!("{request:?}").contains("Typed"));
    }
});
