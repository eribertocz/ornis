//! `manifest.json` of a backup (BKP-2.1) from any bytes: what is read names only files that travel (BKP-2.7), and is
//! written again as the same manifest.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_backup::{Manifest, Names};

fuzz_target!(|data: &[u8]| {
    let Some(manifest) = Manifest::read(data) else {
        return;
    };
    for part in &manifest.parts {
        let mut names = Names::default();
        for file in &part.files {
            assert!(!file.path.starts_with('/') && !file.path.split('/').any(|name| name == ".."));
            names
                .add(file.path.strip_suffix('/').unwrap_or(&file.path))
                .expect("it travels");
        }
    }
    let written = serde_json::to_vec(&manifest).expect("written");
    assert_eq!(Manifest::read(&written), Some(manifest));
});
