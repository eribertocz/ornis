//! What a notice says of a setting that somebody changed (ACS-3.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::{Catalogs, Key, Language};
use ornis_clock::Zone;
use ornis_notices::{Cause, Person};

/// The notice names a setting with the words of a person, and never with its braces nor its key (ACS-3.7).
#[test]
fn acs_3_7_the_item_of_a_change_has_its_words() {
    let catalogs = Catalogs::read().expect("the catalogs");
    let english = catalogs.of(Language::ENGLISH).expect("English");
    let zone = Zone::named("UTC").expect("a zone");
    for (action, item, words) in [
        (
            Key::RECORD_SETTING_CHANGED,
            "backup.folder",
            "Setting changed: folder of the backups",
        ),
        (
            Key::RECORD_SETTING_CHANGED,
            "backup.daily_kept",
            "Setting changed: number of backups that are kept",
        ),
        (
            Key::RECORD_SETTING_CHANGED,
            "backup.weekly_kept",
            "Setting changed: number of backups that are kept",
        ),
        (
            Key::RECORD_SETTING_CHANGED,
            "seals.outside_copy",
            "Setting changed: outside copy of the seals",
        ),
        (
            Key::RECORD_NOT_WANTED,
            "outside-copy",
            "Marked as not wanted: outside copy of the seals",
        ),
        // One without words stays as the record names it.
        (
            Key::RECORD_SETTING_CHANGED,
            "another.key",
            "Setting changed: another.key",
        ),
    ] {
        let cause = Cause::SensitiveChange {
            person: Person {
                issuer: "https://identity.example".into(),
                subject: "ana".into(),
            },
            name: "ana".into(),
            action,
            item: Some(item.to_owned()),
        };
        let expected = format!("ana made an important change: {words}. Check that it was expected.");
        assert_eq!(english.render(&cause.message(&zone)), expected);
        let kept: Cause = serde_json::from_value(serde_json::to_value(&cause).expect("JSON")).expect("read");
        assert_eq!(kept, cause);
    }
}
