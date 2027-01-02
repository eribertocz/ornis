//! What a person chooses on the console, in the configuration that a person wrote (BKP-1.8, BKP-4.2): nothing makes `ornis` panic,
//! what is written is TOML that says what was chosen, and everything else says what it said.
#![no_main]

use libfuzzer_sys::fuzz_target;
use ornis_configuration::{with_backup, with_seals_folder};
use std::path::Path;

/// The keys that each change writes.
const KEYS: [(&str, &[&str]); 2] = [
    ("backup", &["folder", "daily_kept"]),
    ("seals", &["folder", "outside_copy"]),
];

fn read(bytes: &[u8]) -> Option<toml::Table> {
    std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}')
        .parse()
        .ok()
}

/// `table` without what a change writes, as text: a number that is none is not equal to itself.
fn rest(mut table: toml::Table) -> String {
    for (section, keys) in KEYS {
        let Some(own) = table.get_mut(section).and_then(toml::Value::as_table_mut) else {
            continue;
        };
        for key in keys {
            own.remove(*key);
        }
        if own.is_empty() {
            table.remove(section);
        }
    }
    format!("{table:?}")
}

fuzz_target!(|input: (&str, &str, u32)| {
    let (folder, text, daily) = input;
    let (path, before) = (Path::new(folder), read(text.as_bytes()));
    let backup = with_backup(text.as_bytes(), Some(path), (Some(daily), None));
    let seals = with_seals_folder(text.as_bytes(), path);
    for (section, written) in [("backup", backup), ("seals", seals)] {
        let Ok(written) = written else { continue };
        let found = read(&written).expect("TOML");
        assert_eq!(found[section]["folder"].as_str(), Some(folder));
        if section == "backup" {
            assert_eq!(found[section]["daily_kept"].as_integer(), Some(i64::from(daily)));
        } else {
            assert_eq!(found[section]["outside_copy"].as_str(), Some("folder"));
        }
        if let Some(before) = before.clone() {
            assert_eq!(rest(found), rest(before));
        }
    }
});
