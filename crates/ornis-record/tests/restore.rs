//! The entries of a restore (BKP-5.2, ADM-6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::FixedClock;
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_random::{CountingRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, RECORD_FILE, Record, Target, TargetMember};
use std::sync::Arc;

/// The instant that a restore goes back to is one more member, in its place of the canonical form.
#[test]
fn adm_6_1_and_bkp_5_2_the_entries_of_a_restore_say_the_instant_that_it_goes_back_to() {
    let disk = SimulatedDisk::new();
    let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
    let since = "2026-12-21T02:30:00Z";
    let target = Target::new()
        .with(TargetMember::Subject, "ana")
        .with(TargetMember::Since, since)
        .with(TargetMember::Row, "0.3.0");
    let entry = NewEntry {
        actor: Actor::ORNIS,
        action: Action::Restore,
        target,
        task: TaskIdentifier::draw(&CountingRandomness::starting_at(0)).expect("an identifier"),
    };
    record
        .append(&FixedClock::at_unix_seconds(1_800_000_000), entry)
        .expect("written");
    let file = FileName::new(RECORD_FILE).expect("a name");
    let written = String::from_utf8(disk.read(&file).expect("read").expect("a record")).expect("text");
    assert!(
        written.contains(&format!(
            r#""target":{{"row":"0.3.0","since":"{since}","subject":"ana"}}"#
        )),
        "{written}"
    );
    let (record, examination) = Record::open(Arc::new(disk)).expect("opened");
    assert_eq!(examination.altered, None);
    let read = record.read(1, 1).expect("read");
    assert_eq!(read[0].target.known.get(TargetMember::Since), Some(since));
    assert!(read[0].target.later.is_empty());
}
