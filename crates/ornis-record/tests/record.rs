//! The record of `ornis` (ADM-6): its form, its chain, its last entry and its faults.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::{Clock, FixedClock};
use ornis_durable::{Disk, DiskError, Fault, FileName, SimulatedDisk, Sync};
use ornis_random::{CountingRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, HEAD_FILE, NewEntry, Outcome, Outside, RECORD_FILE, Record, Target, TargetMember};
use std::sync::Arc;
use std::time::Duration;

fn file(name: &str) -> FileName {
    FileName::new(name).expect("a file name")
}

fn task() -> TaskIdentifier {
    TaskIdentifier::draw(&CountingRandomness::starting_at(0)).expect("an identifier")
}

fn clock() -> FixedClock {
    FixedClock::at_unix_seconds(1_800_000_000)
}

fn backup(item: &str) -> NewEntry {
    NewEntry {
        actor: Actor::ORNIS,
        action: Action::Backup,
        target: Target::new().with_outcome(Outcome::Done).with(TargetMember::Item, item),
        task: task(),
    }
}

fn review() -> NewEntry {
    NewEntry {
        actor: Actor::Person {
            issuer: "https://identity.example".into(),
            subject: "person-1".into(),
        },
        action: Action::RecordReviewed,
        target: Target::new(),
        task: task(),
    }
}

/// A disk whose record has `count` entries.
fn disk_with(count: usize) -> SimulatedDisk {
    let disk = SimulatedDisk::new();
    let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("a record");
    for number in 0..count {
        record
            .append(&clock(), backup(&format!("copy-{number}")))
            .expect("written");
    }
    disk
}

fn lines(disk: &SimulatedDisk) -> Vec<String> {
    let bytes = disk.read(&file(RECORD_FILE)).expect("readable").unwrap_or_default();
    let text = String::from_utf8(bytes).expect("text");
    text.split_inclusive('\n').map(str::to_owned).collect()
}

fn write_lines(disk: &SimulatedDisk, lines: &[String]) {
    disk.write(&file(RECORD_FILE), lines.concat().as_bytes())
        .expect("written");
}

/// The number of entries and the first one that fails.
fn examine(disk: &SimulatedDisk) -> (u64, Option<u64>) {
    let (_, examination) = Record::open(Arc::new(disk.clone())).expect("opened");
    (examination.entries, examination.altered)
}

#[test]
fn adm_6_1_an_entry_is_one_canonical_line_with_the_fields_of_the_table() {
    let disk = disk_with(1);
    let zeros = "0".repeat(64);
    assert_eq!(
        lines(&disk),
        [format!(
            "{{\"action\":\"backup\",\"actor\":\"ornis\",\"entry\":1,\"instant\":\"2027-01-15T08:00:00.000Z\",\
             \"previous\":\"{zeros}\",\"target\":{{\"item\":\"copy-0\",\"outcome\":\"done\"}},\
             \"task\":\"000102030405060708090a0b0c0d0e0f\"}}\n"
        )]
    );
    let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
    record.append(&clock(), review()).expect("written");
    let second = &lines(&disk)[1];
    assert!(second.contains("\"actor\":{\"issuer\":\"https://identity.example\",\"subject\":\"person-1\"}"));
    let read = record.read(2, 10).expect("read");
    assert_eq!((read.len(), read[0].entry, read[0].instant), (1, 2, clock().now()));
}

#[test]
fn adm_6_2_each_entry_holds_the_digest_of_the_previous_one() {
    let lines = lines(&disk_with(3));
    for pair in lines.windows(2) {
        let bytes = pair[0].trim_end().as_bytes();
        let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes);
        let digits: String = digest.as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        assert!(pair[1].contains(&format!("\"previous\":\"{digits}\"")));
    }
}

#[test]
fn adm_6_2_case_7_any_change_removal_or_other_order_is_found() {
    let whole = lines(&disk_with(6));
    let altered = |change: &dyn Fn(&mut Vec<String>)| {
        let disk = disk_with(6);
        let mut lines = whole.clone();
        change(&mut lines);
        write_lines(&disk, &lines);
        examine(&disk).1
    };
    assert_eq!(altered(&|_| {}), None);
    for index in 0..6 {
        let number = Some(index as u64 + 1);
        let next = Some(index as u64 + 2);
        let changed = altered(&|lines| lines[index] = lines[index].replace("copy", "none"));
        assert_eq!(changed, if index == 5 { number } else { next }, "changed {number:?}");
        assert_eq!(
            altered(&|lines| drop(lines.remove(index))),
            number,
            "removed {number:?}"
        );
        let spaced = altered(&|lines| lines[index] = lines[index].replace("\"entry\":", "\"entry\": "));
        assert_eq!(spaced, number, "not canonical {number:?}");
        let twice = altered(&|lines| lines.insert(index, lines[index].clone()));
        assert_eq!(twice, next, "twice {number:?}");
    }
    for index in 0..5 {
        assert_eq!(altered(&|lines| lines.swap(index, index + 1)), Some(index as u64 + 1));
    }
    assert_eq!(altered(&|lines| lines.clear()), Some(1));
    assert_eq!(altered(&|lines| lines.push("{}\n".into())), Some(7));
}

#[test]
fn adm_6_4_case_7b_the_last_entry_altered_or_removed_is_found_and_a_power_cut_accepted() {
    let disk = disk_with(3);
    let head = disk.read(&file(HEAD_FILE)).expect("readable").expect("a head");
    let text = String::from_utf8(head.clone()).expect("text");
    assert!(text.starts_with("{\"version\":1,\"entries\":3,\"head\":\""), "{text}");

    let mut shorter = lines(&disk);
    shorter.pop();
    write_lines(&disk, &shorter);
    assert_eq!(examine(&disk), (2, Some(3)));

    // One entry more than the head says is a power cut between both writes; two are not.
    let disk = disk_with(4);
    disk.write(&file(HEAD_FILE), &head).expect("written");
    assert_eq!(examine(&disk), (4, None));
    let disk = disk_with(5);
    disk.write(&file(HEAD_FILE), &head).expect("written");
    assert_eq!(examine(&disk), (5, Some(4)));

    // Without its head, or with one that is not a document, two entries are not explained by a cut.
    for (entries, altered) in [(0, None), (1, None), (2, Some(1))] {
        let disk = disk_with(entries);
        disk.remove(&file(HEAD_FILE)).expect("removed");
        assert_eq!(examine(&disk).1, altered, "{entries}");
        disk.write(&file(HEAD_FILE), b"{\"version\":2}").expect("written");
        assert_eq!(examine(&disk).1, Some(entries as u64 + 1), "{entries}");
    }
}

#[test]
fn adm_6_5_case_7c_an_altered_record_goes_on_and_is_repaired_by_nobody() {
    let disk = disk_with(4);
    let mut changed = lines(&disk);
    changed[1] = "not an entry\n".into();
    write_lines(&disk, &changed);
    let (mut record, examination) = Record::open(Arc::new(disk.clone())).expect("opened");
    assert_eq!((examination.entries, examination.altered), (4, Some(2)));
    record.append(&clock(), backup("later")).expect("written");
    assert_eq!(lines(&disk)[..4], changed[..]);
    assert_eq!(examine(&disk), (5, Some(2)));

    record.append(&clock(), review()).expect("written");
    record.append(&clock(), backup("after the review")).expect("written");
    assert_eq!(examine(&disk), (7, None));
    let mut again = lines(&disk);
    again.remove(6);
    write_lines(&disk, &again);
    assert_eq!(examine(&disk), (6, Some(7)));
}

/// The digest of the bytes of `lines`, as the member `before` writes it.
fn digits_of(lines: &[String]) -> String {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, lines.concat().as_bytes());
    digest.as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// An altered record whose alteration an administrator reviewed: entry 2 changed, 5 the review.
fn reviewed() -> (SimulatedDisk, Vec<String>) {
    let disk = disk_with(4);
    let mut changed = lines(&disk);
    changed[1] = changed[1].replace("copy", "none");
    write_lines(&disk, &changed);
    let (mut record, examination) = Record::open(Arc::new(disk.clone())).expect("opened");
    assert_eq!(examination.altered, Some(3));
    record.append(&clock(), review()).expect("written");
    record.append(&clock(), backup("later")).expect("written");
    assert_eq!(examine(&disk), (6, None));
    let lines = lines(&disk);
    (disk, lines)
}

#[test]
fn adm_6_6_case_7d_a_change_after_the_review_is_an_alteration_again() {
    let (disk, whole) = reviewed();
    let before = format!("\"target\":{{\"before\":\"{}\"}}", digits_of(&whole[..4]));
    assert!(whole[4].contains(&before), "{}", whole[4]);
    let altered = |change: &dyn Fn(&mut Vec<String>)| {
        let mut lines = whole.clone();
        change(&mut lines);
        write_lines(&disk, &lines);
        examine(&disk).1
    };
    assert_eq!(altered(&|_| {}), None);
    assert_eq!(altered(&|lines| lines[2] = lines[2].replace("copy", "none")), Some(3));
    assert_eq!(altered(&|lines| lines.swap(0, 2)), Some(1));
    // What was altered before the review changes again, or comes back whole.
    assert_eq!(altered(&|lines| lines[1] = lines[1].replace("none", "more")), Some(3));
    assert_eq!(altered(&|lines| lines[1] = lines[1].replace("none", "copy")), Some(5));

    // Each one is cleared by a review of its own, and only by one that continues the chain.
    altered(&|lines| lines.swap(0, 2));
    let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
    record.append(&clock(), review()).expect("written");
    assert_eq!(examine(&disk), (7, None));
}

#[test]
fn adm_6_6_case_7e_the_number_of_an_entry_is_that_of_its_line() {
    let disk = disk_with(4);
    let mut changed = lines(&disk);
    let huge = format!("\"entry\":{}", u64::MAX);
    changed[1] = changed[1].replace("\"entry\":2", &huge);
    write_lines(&disk, &changed);
    assert_eq!(examine(&disk), (4, Some(2)));
    let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
    assert_eq!(record.read(2, 1).expect("read")[0].entry, u64::MAX);
    record.append(&clock(), review()).expect("written");
    assert_eq!(examine(&disk), (5, None));
    assert!(lines(&disk)[4].contains("\"entry\":5,"));
}

#[test]
fn adm_6_6_case_7e_a_review_that_does_not_continue_the_chain_clears_nothing() {
    let (disk, whole) = reviewed();
    let zeros = "0".repeat(64);
    let previous = whole[4].find("\"previous\":\"").expect("a chain") + "\"previous\":\"".len();
    let mut other_chain = whole.clone();
    other_chain[4].replace_range(previous..previous + 64, &zeros);
    let mut other_number = whole.clone();
    other_number[4] = other_number[4].replace("\"entry\":5", "\"entry\":6");
    let mut no_digest = whole;
    let digest = no_digest[4].find("\"before\":\"").expect("a digest") + "\"before\":\"".len();
    no_digest[4].replace_range(digest..digest + 64, &zeros);
    for lines in [other_chain, other_number, no_digest] {
        write_lines(&disk, &lines[..5]);
        disk.remove(&file(HEAD_FILE)).expect("removed");
        let head = Record::open(Arc::new(disk.clone())).expect("opened").0.head().1;
        let head = format!("{{\"version\":1,\"entries\":5,\"head\":\"{head}\"}}");
        disk.write(&file(HEAD_FILE), head.as_bytes()).expect("written");
        assert_eq!(examine(&disk), (5, Some(3)), "{}", lines[4]);
    }
}

#[test]
fn adm_6_7_case_7f_a_last_line_without_its_end() {
    let whole = lines(&disk_with(3));
    let ended_by = |last: &str| {
        let disk = disk_with(2);
        disk.append(&file(RECORD_FILE), last.as_bytes(), Sync::Durable)
            .expect("written");
        let found = examine(&disk);
        assert_eq!(examine(&disk), found, "the same at every start");
        (found, lines(&disk))
    };
    let third = whole[2].trim_end();
    assert_eq!(ended_by(&third[..third.len() / 2]), ((2, None), whole[..2].to_vec()));
    assert_eq!(ended_by(third), ((3, None), whole.clone()));
    for other in [
        third.replace("\"entry\":3", "\"entry\":4"),
        third.replace("\"entry\":3", "\"entry\": 3"),
        whole[1].trim_end().to_owned(),
    ] {
        let kept = [&whole[..2], &[format!("{other}\n")]].concat();
        assert_eq!(ended_by(&other), ((3, Some(3)), kept), "{other}");
    }
}

/// The third entry as a later version could write it, with an action and members that this one does
/// not know.
fn of_a_later_version(line: &str) -> String {
    line.replace("\"action\":\"backup\"", "\"action\":\"plan.signed\"")
        .replace("\"target\":{", "\"target\":{\"area\":\"one\",")
        .replace("\"outcome\":\"done\"", "\"outcome\":\"done\",\"plan\":\"plan-1\"")
}

#[test]
fn adm_6_8_case_7g_an_entry_of_a_later_version_is_kept_and_shown() {
    let whole = lines(&disk_with(3));
    let third = of_a_later_version(whole[2].trim_end());
    // With its line end, and as a power cut leaves it.
    for ending in ["\n", ""] {
        let disk = disk_with(2);
        disk.append(&file(RECORD_FILE), format!("{third}{ending}").as_bytes(), Sync::Durable)
            .expect("written");
        assert_eq!(examine(&disk), (3, None));
        let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
        assert!(!record.ends_with(Action::Backup, task()));
        let read = record.read(3, 1).expect("read");
        assert_eq!(read[0].action.to_string(), "plan.signed");
        assert_eq!(read[0].action.known(), None);
        assert_eq!(read[0].target.known.get(TargetMember::Item), Some("copy-2"));
        assert_eq!(read[0].target.later["plan"], "plan-1");
        record.append(&clock(), backup("later")).expect("written");
        assert_eq!(examine(&disk), (4, None));
        assert_eq!(lines(&disk)[2], format!("{third}\n"));
        assert_eq!(record.read(4, 1).expect("read")[0].action.to_string(), "backup");
    }
    // Its chain wrong, or another form than that of the table.
    let mut other_chain = third.clone();
    let digest = third.find("\"previous\":\"").expect("a chain") + "\"previous\":\"".len();
    other_chain.replace_range(digest..digest + 64, &"0".repeat(64));
    for altered in [
        other_chain,
        third.replace("\"entry\":3", "\"entry\":4"),
        third.replace("\"plan.signed\"", "7"),
        third.replace("\"plan-1\"", "{}"),
        third.replace("\"actor\":\"ornis\"", "\"actor\":\"other\""),
        third.replace(
            "{\"area\":\"one\",\"item\":\"copy-2\"",
            "{\"item\":\"copy-2\",\"area\":\"one\"",
        ),
        third.replace("\"area\":\"one\"", "\"area\":\"one\",\"area\":\"one\""),
        third.replace("\"task\":", "\"plan\":\"x\",\"task\":"),
    ] {
        assert_ne!(altered, third);
        let disk = disk_with(2);
        disk.append(&file(RECORD_FILE), format!("{altered}\n").as_bytes(), Sync::Durable)
            .expect("written");
        assert_eq!(examine(&disk), (3, Some(3)), "{altered}");
    }
}

#[test]
fn adm_6_8_case_7h_a_name_that_is_no_key_is_an_alteration() {
    let whole = lines(&disk_with(3));
    let third = of_a_later_version(whole[2].trim_end());
    // The names as JSON writes them, each in its canonical form.
    let long = "a".repeat(65);
    let names = [
        "",
        "Plan.signed",
        "plan signed",
        "plan-signed",
        "plan\\n",
        "\\u001b[2j",
        "pl\u{e1}n",
        &long,
    ];
    for name in names {
        let action = third.replace("plan.signed", name);
        // The names that sort before `item` take the place of `area`, the others that of `plan`.
        let member = |old: &str| third.replace(&format!("\"{old}\":"), &format!("\"{name}\":"));
        for altered in [action, member("area"), member("plan")] {
            assert_ne!(altered, third);
            let disk = disk_with(2);
            disk.append(&file(RECORD_FILE), format!("{altered}\n").as_bytes(), Sync::Durable)
                .expect("written");
            assert_eq!(examine(&disk), (3, Some(3)), "{altered}");
            let (record, _) = Record::open(Arc::new(disk)).expect("opened");
            assert_eq!(
                record.read(3, 1),
                Ok(vec![]),
                "nothing of it reaches a screen: {altered}"
            );
        }
    }
    // The longest key, and every character of one.
    for name in ["a".repeat(64), "a".to_owned(), "plan_2.z09".to_owned()] {
        let disk = disk_with(2);
        let line = third
            .replace("plan.signed", &name)
            .replace("\"plan\":", &format!("\"plan{}\":", &name[..name.len().min(60)]));
        disk.append(&file(RECORD_FILE), format!("{line}\n").as_bytes(), Sync::Durable)
            .expect("written");
        assert_eq!(examine(&disk), (3, None), "{line}");
    }
}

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
        action: Action::Restore,
        target,
        ..backup("copy-1")
    };
    record.append(&clock(), entry).expect("written");
    let written = &lines(&disk)[0];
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

#[test]
fn adm_6_1_an_outcome_is_one_of_the_three() {
    for (outcome, altered) in [("done", None), ("finished", None), ("undone", None), ("other", Some(1))] {
        let disk = disk_with(1);
        let changed = lines(&disk)[0].replace("\"done\"", &format!("\"{outcome}\""));
        write_lines(&disk, &[changed]);
        disk.remove(&file(HEAD_FILE)).expect("removed");
        assert_eq!(examine(&disk).1, altered, "{outcome}");
    }
}

#[test]
fn adm_6_1_a_power_cut_at_any_byte_leaves_the_entry_whole_or_absent() {
    let length = lines(&disk_with(2))[1].len();
    let head_length = 160;
    let mut kept = [0, 0];
    for (call, size) in [(0, length), (1, head_length), (2, 1)] {
        for bytes in 0..=size {
            let disk = disk_with(1);
            let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
            disk.fault_at(call, Fault::CutAfter(bytes));
            let written = record.append(&clock(), backup("copy-1"));
            drop(record);
            disk.start_again();
            let (entries, altered) = examine(&disk);
            assert_eq!(altered, None, "call {call}, byte {bytes}");
            assert!(entries == 2 || written.is_err(), "call {call}, byte {bytes}");
            kept[entries as usize - 1] += 1;
            let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
            record.append(&clock(), backup("later")).expect("written");
            assert_eq!(examine(&disk), (entries + 1, None));
        }
    }
    assert!(kept.iter().all(|times| *times > 0), "{kept:?}");
}

#[test]
fn adm_6_4_two_power_cuts_in_a_row_before_the_head_are_no_alteration() {
    for entries in 0..3 {
        let disk = disk_with(entries);
        for _ in 0..2 {
            let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
            // The head that is behind is replaced first, then the entry is written.
            let behind = usize::from(record.head().0 > entries as u64) * 2;
            disk.fault_at(behind + 1, Fault::CutAfter(0));
            record.append(&clock(), backup("x")).expect("the entry is written");
            disk.start_again();
            assert_eq!(examine(&disk).1, None, "{entries}");
        }
        assert_eq!(examine(&disk).0, entries as u64 + 2);
    }
}

#[test]
fn arc_4_4_a_failed_write_leaves_the_record_as_before() {
    for bytes in [0, 10, 200] {
        let disk = disk_with(1);
        let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
        disk.fault_at(0, Fault::FillAfter(bytes));
        assert_eq!(
            record.append(&clock(), backup("x")).map_err(|error| error.0),
            Err(DiskError::Full)
        );
        assert_eq!(lines(&disk).len(), 1);
        disk.make_room();
        record.append(&clock(), backup("x")).expect("written");
        assert_eq!(examine(&disk), (2, None));
    }
    // The head alone fails: the entry stays, and the head follows before the next one.
    let disk = disk_with(1);
    let (mut record, _) = Record::open(Arc::new(disk.clone())).expect("opened");
    disk.fault_at(1, Fault::Fail);
    record.append(&clock(), backup("x")).expect("the entry is written");
    assert_eq!(examine(&disk), (2, None));
    record.append(&clock(), backup("y")).expect("written");
    assert_eq!(examine(&disk), (3, None));
}

#[test]
fn adm_6_2_the_line_end_removed_from_the_last_entry_changes_nothing_that_was_told() {
    let disk = disk_with(2);
    let text = lines(&disk).concat();
    disk.write(&file(RECORD_FILE), text.trim_end().as_bytes())
        .expect("written");
    assert_eq!(examine(&disk), (2, None));
    assert_eq!(lines(&disk).concat(), text);
    // Bytes at the end that the head knows as an entry are kept, and fail.
    disk.write(&file(RECORD_FILE), &text.as_bytes()[..text.len() - 5])
        .expect("written");
    assert_eq!(examine(&disk), (2, Some(2)));
    assert_eq!(lines(&disk).len(), 2);
}

#[test]
fn adm_6_3_the_record_is_read_in_parts() {
    let disk = disk_with(5);
    let (record, _) = Record::open(Arc::new(disk)).expect("opened");
    let numbers = |first, count| -> Vec<u64> {
        let entries = record.read(first, count).expect("read");
        entries.iter().map(|entry| entry.entry).collect()
    };
    assert_eq!(numbers(2, 2), [2, 3]);
    assert_eq!(numbers(5, 9), [5]);
    assert_eq!(numbers(1, 0), [0; 0]);
    assert!(record.ends_with(Action::Backup, task()));
    assert!(!record.ends_with(Action::TaskSettled, task()));
}

#[test]
fn adm_6_2_100_000_entries_are_checked_in_less_than_2_seconds() {
    let one = disk_with(3);
    // The entries are written in one call: what is measured is the check.
    let source = SimulatedDisk::new();
    let (mut record, _) = Record::open(Arc::new(source.clone())).expect("a record");
    let all = SimulatedDisk::new();
    let mut length = 0;
    let mut batch = Vec::new();
    for number in 0..100_000 {
        record
            .append(&clock(), backup(&format!("copy-{number}")))
            .expect("written");
        if number % 1_000 == 999 {
            let bytes = source.read(&file(RECORD_FILE)).expect("readable").expect("a record");
            batch.extend_from_slice(&bytes[length..]);
            length = bytes.len();
        }
    }
    all.append(&file(RECORD_FILE), &batch, Sync::Durable).expect("written");
    let head = source.read(&file(HEAD_FILE)).expect("readable").expect("a head");
    all.write(&file(HEAD_FILE), &head).expect("written");
    assert_eq!(examine(&one), (3, None));
    let start = std::time::Instant::now();
    assert_eq!(examine(&all), (100_000, None));
    let time = start.elapsed();
    assert!(time.as_millis() < 2_000, "{time:?}");
}

/// Case 17c of `backup.md`: a record that was written again has a right chain, and what was signed outside says otherwise.
#[test]
fn bkp_4_7_case_17c_an_entry_that_is_not_as_it_was_stamped_is_an_alteration_until_a_review() {
    let open = |disk: &SimulatedDisk| Record::open(Arc::new(disk.clone())).expect("a record");
    let at = |seconds| clock().now() + Duration::from_secs(seconds);
    let (record, _) = open(&disk_with(3));
    let stamp = |record: &Record, instant| {
        let (entry, head) = record.head();
        Outside { entry, head, instant }
    };
    let known = [stamp(&open(&disk_with(2)).0, at(0)), stamp(&record, at(1))];
    assert_eq!(record.first_unlike(&known), Ok(None));
    assert_eq!(record.first_unlike(&[]), Ok(None));
    // Written again from the second entry on, with a chain that is right.
    let again = disk_with(1);
    let (mut record, _) = open(&again);
    for _ in 0..4 {
        record.append(&clock(), backup("another")).expect("written");
    }
    let (record, examination) = open(&again);
    assert_eq!(examination.altered, None, "the chain alone does not see it");
    assert_eq!(record.first_unlike(&known), Ok(Some(2)));
    assert_eq!(record.first_unlike(&known[1..]), Ok(Some(3)));
    // Fewer entries than were stamped.
    let shorter = disk_with(1);
    let (mut record, _) = open(&shorter);
    assert_eq!(record.first_unlike(&known[1..]), Ok(Some(2)));
    // An administrator reviewed it: what was signed before is known, and what is signed later counts.
    let later = FixedClock::at_unix_seconds(1_800_000_100);
    record.append(&later, review()).expect("written");
    record.append(&later, backup("more")).expect("written");
    assert_eq!(record.first_unlike(&known), Ok(None));
    let wrong = Outside {
        instant: at(200),
        ..known[1]
    };
    assert_eq!(record.first_unlike(&[known[0], wrong]), Ok(Some(3)));
    let right = stamp(&record, at(200));
    assert_eq!(record.first_unlike(&[right]), Ok(None));
}
