//! What `ornis` reads about its backups from any bytes (BKP-1.9, BKP-1.10): the file that says which folder it is, on a disk
//! of anybody; the list of the state folder; and an answer of the backup helper, which never shows its key.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::backup::{Answer, KeptBackups, folder_identifier};

fuzz_target!(|data: &[u8]| {
    if let Some(identifier) = folder_identifier(data) {
        assert!(identifier.len() == 32 && identifier.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    if let Ok(known) = serde_json::from_slice::<KeptBackups>(data) {
        let written = serde_json::to_vec(&known).expect("written");
        assert_eq!(serde_json::from_slice::<KeptBackups>(&written).ok(), Some(known));
    }
    if let Ok(answer) = serde_json::from_slice::<Answer>(data) {
        let key = answer.recovery_key.as_ref().filter(|key| key.len() > 20);
        assert!(key.is_none_or(|key| !format!("{answer:?}").contains(key.as_str())));
    }
});
