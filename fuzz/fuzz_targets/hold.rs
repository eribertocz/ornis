//! The hold and the pause, which `ornis` writes and programs with more rights read (PRC-7.3, PRC-7.8, PRC-3.2). Whatever they
//! say, a service that one of them names starts only with the permission of the task that holds it.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_durable::DocumentError;
use ornis_module::{Hold, Pause, may_start};

fuzz_target!(|data: &[u8]| {
    let read = || serde_json::from_slice::<Hold>(data).map(Some).map_err(|_| DocumentError::Format);
    let pause = || serde_json::from_slice::<Pause>(data).map(Some).map_err(|_| DocumentError::Format);
    let none = Ok(None);
    let alone = may_start("ceyx", &read(), &none, &Ok(None));
    let is_held = match read() {
        Ok(Some(hold)) => {
            let is_held = hold.services.contains("ceyx");
            assert_eq!(alone, !is_held);
            is_held
        }
        _ => {
            assert!(!alone);
            false
        }
    };
    // The same file as its own permission opens exactly what it holds.
    assert_eq!(may_start("ceyx", &read(), &read(), &Ok(None)), read().is_ok());
    // As a pause it stops what it names, and everything when it cannot be read.
    let is_going = matches!(pause(), Ok(Some(pause)) if !pause.services.contains("ceyx"));
    assert_eq!(may_start("ceyx", &Ok(None), &none, &pause()), is_going);
    // Only what a task holds and opens starts meanwhile, whatever the pause says.
    let unknown = Err(DocumentError::Format);
    assert_eq!(may_start("ceyx", &read(), &read(), &unknown), is_held);
});
