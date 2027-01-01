//! The name of a file of a folder that anybody writes, or that a browser sends (BKP-5.1): it never panics, and only the exact name
//! that `ornis` gives to a backup or to an archive is one.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis::backup::{Kind, named};
use ornis_backup::{archive_name, backup_name};

fuzz_target!(|name: &str| {
    if let Some((kind, instant)) = named(name) {
        let whole = match kind {
            Kind::Backup => backup_name(instant),
            Kind::Archive => archive_name(instant),
            Kind::Partial => unreachable!("a name does not say it"),
        };
        assert_eq!(whole, name);
        assert!(!name.contains(['/', '\\', '\0']));
    }
});
