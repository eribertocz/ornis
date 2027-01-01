//! The folder of the backups and how many are kept change their own keys and nothing else (BKP-1.8).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis_configuration::{Configuration, OutsideCopy, with_backup, with_seals_folder};
use std::path::Path;

/// A folder of the system where the test runs.
const FOLDER: &str = if cfg!(windows) { r"D:\copies" } else { "/srv/copies" };

#[test]
fn bkp_1_8_only_what_a_person_changed_is_written_and_the_rest_stays_as_it_was() {
    for text in [
        "",
        "# Ours.\n[backup]\ndaily_kept = 9 # enough\n",
        "backup.weekly_kept = 2\nlanguage = 'es'\n",
    ] {
        let before = Configuration::parse(text.as_bytes()).expect("valid").backup;
        let changed = with_backup(text.as_bytes(), Some(Path::new(FOLDER)), (Some(14), None)).expect("changed");
        let after = Configuration::parse(&changed).expect("valid").backup;
        assert_eq!(after.folder.as_deref(), Some(Path::new(FOLDER)));
        assert_eq!((after.daily_kept, after.weekly_kept), (14, before.weekly_kept));
        let changed = String::from_utf8(changed).expect("text");
        assert!(
            text.lines()
                .filter(|line| !line.contains("daily_kept"))
                .all(|line| changed.contains(line)),
            "{changed}"
        );
        assert_eq!(changed.contains("# enough"), text.contains("# enough"), "{changed}");
        assert_eq!(
            with_backup(text.as_bytes(), None, (None, None)).expect("the same"),
            text.as_bytes()
        );
    }
}

#[test]
fn bkp_1_8_numbers_out_of_their_range_and_a_folder_that_is_not_whole_are_refused() {
    for (daily, weekly) in [(0, 1), (32, 1), (1, 53)] {
        assert!(
            with_backup(b"", None, (Some(daily), Some(weekly))).is_err(),
            "{daily} {weekly}"
        );
    }
    assert!(with_backup(b"", Some(Path::new("copies")), (None, None)).is_err());
}

#[test]
fn bkp_4_2_a_folder_for_the_seals_is_written_with_the_choice() {
    let changed = with_seals_folder(b"[seals]\noutside_copy = 'not_wanted'\n", Path::new(FOLDER)).expect("changed");
    let seals = Configuration::parse(&changed).expect("valid").seals;
    assert_eq!(
        (seals.outside_copy, seals.folder.as_deref()),
        (Some(OutsideCopy::Folder), Some(Path::new(FOLDER)))
    );
}
