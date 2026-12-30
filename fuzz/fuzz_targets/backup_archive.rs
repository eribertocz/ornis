//! What is inside of a backup, once it is opened (BKP-2.1), from any bytes: it is never taken for right without the
//! signature, never makes the program use more memory than its limits, and no file of it is called right by itself.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_backup::{BackupError, Signer, Signers, SigningKey, read_opened};

fuzz_target!(|data: &[u8]| {
    // The seed of the corpus is signed by this key.
    let signing = SigningKey::parse(&"07".repeat(32)).expect("a key");
    // Who signed may come in the archive itself (BKP-5.1): nobody is accepted who is not the one expected.
    let signers = |keys: &[u8]| {
        let signer = std::str::from_utf8(keys).ok().and_then(|keys| Signer::parse(keys).ok());
        signer
            .filter(|signer| *signer == signing.signer())
            .into_iter()
            .collect()
    };
    if let Ok(checked) = read_opened(data, Signers::Inside("ornis/key", &signers)) {
        assert_eq!(checked.signed().signer, signing.signer());
    }
    match read_opened(data, &[signing.signer()]) {
        Ok(checked) => {
            let manifest = checked.manifest();
            assert_eq!(manifest.parts[0].name, "ornis");
            assert!(manifest.bytes() < data.len() as u64);
        }
        Err(BackupError::System(kind)) => panic!("no system is touched: {kind}"),
        Err(_) => {}
    }
});
