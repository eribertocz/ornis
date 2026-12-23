//! The hold, which `ornis` writes and programs with more rights read (PRC-7.3, PRC-7.8). Whatever it
//! says, a service that it names starts only with the permission of the same task.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_durable::DocumentError;
use ornis_module::{Hold, may_start};

fuzz_target!(|data: &[u8]| {
    let read = || serde_json::from_slice::<Hold>(data).map(Some).map_err(|_| DocumentError::Format);
    let none = Ok(None);
    let alone = may_start("ceyx", &read(), &none);
    match read() {
        Ok(Some(hold)) => assert_eq!(alone, !hold.services.contains("ceyx")),
        _ => assert!(!alone),
    }
    // The same file as its own permission opens exactly what it holds.
    assert_eq!(may_start("ceyx", &read(), &read()), read().is_ok());
});
