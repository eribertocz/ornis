//! The lasting notices (NTC) and the room of a disk (PRC-8.2).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::{Catalogs, Key, Language, Message};
use ornis_clock::{Clock, FixedClock, Zone, instant};
use ornis_durable::{Disk, FileName, Room, SimulatedDisk};
use ornis_notices::{
    Board, CannotClose, Cause, CertificateLevel, DiskLevel, Letter, Mail, MailError, MemoryMail, NOTICES_FILE,
};
use ornis_notices::{Person, Role, Severity, Viewer, disk_level};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, SystemTime};

fn now() -> SystemTime {
    FixedClock::at_unix_seconds(1_800_000_000).now()
}

fn person(subject: &str) -> Person {
    Person {
        issuer: "https://identity.example".into(),
        subject: subject.into(),
    }
}

fn viewer(subject: &str, roles: &[Role]) -> Viewer {
    Viewer {
        person: person(subject),
        roles: roles.iter().copied().collect(),
    }
}

fn administrator() -> Viewer {
    viewer("person-1", &[Role::Administrator])
}

fn disk(level: DiskLevel) -> Cause {
    Cause::DiskRoom {
        folder: "/var/lib/ornis".into(),
        level,
    }
}

fn certificate(level: CertificateLevel) -> Cause {
    let name = "ornis.local".into();
    Cause::Certificate { name, level }
}

/// The roles of the person `subject` differ; every person has the same name.
fn roles_differ(subject: &str) -> Cause {
    Cause::RolesDiffer {
        person: person(subject),
        name: "Ana".into(),
    }
}

/// What the administrator `name` did last.
fn change_by(name: &str, action: Key) -> Cause {
    Cause::SensitiveChange {
        person: person(name),
        name: name.to_owned(),
        action,
        item: None,
    }
}

/// Case 6b of `access.md`: one notice for each acting administrator, for the others, until it is closed.
#[test]
fn acs_3_7_case_6b_closing_what_another_administrator_did_solves_it() {
    let viewer = |name: &str| Viewer {
        person: person(name),
        roles: BTreeSet::from([Role::Administrator]),
    };
    let mut board = Board::default();
    let count = |board: &Board, name: &str| {
        board
            .seen_by(&viewer(name))
            .iter()
            .map(|one| one.count)
            .collect::<Vec<_>>()
    };
    board.happened(change_by("ana", Key::RECORD_ROLE_CHANGED), 1, now());
    board.happened(change_by("ana", Key::RECORD_PERSON_REMOVED), 1, now());
    assert_eq!((count(&board, "leo"), count(&board, "ana")), (vec![2], vec![]));
    let shown = board.seen_by(&viewer("leo"))[0]
        .cause
        .message(&Zone::named("America/Bogota").expect("a zone"));
    let catalogs = Catalogs::read().expect("the catalogs");
    let text = |language| catalogs.of(language).expect("a catalog").render(&shown);
    assert_eq!(
        text(Language::ENGLISH),
        "ana made an important change: Person removed. Check that it was expected."
    );
    assert_eq!(
        text(Language::of_code("es").expect("Spanish")),
        "ana hizo un cambio importante: Persona quitada. Compruebe que era esperado."
    );
    // Whoever did it closes nothing, because it sees nothing.
    let last = change_by("ana", Key::RECORD_PERSON_REMOVED);
    assert_eq!(board.close(&last, &viewer("ana")), Err(CannotClose));
    board.happened(change_by("leo", Key::RECORD_ROLE_CHANGED), 1, now());
    board.close(&last, &viewer("leo")).expect("closed");
    assert_eq!((count(&board, "leo"), count(&board, "ana")), (vec![], vec![1]));
    board.happened(change_by("ana", Key::RECORD_ROLE_CHANGED), 1, now());
    assert_eq!(count(&board, "leo"), [1], "the next one opens it again");
    // It is kept as it is, with how much of the record was told.
    board.tell_up_to(7);
    let kept = serde_json::to_string(&board).expect("JSON");
    assert_eq!(serde_json::from_str::<Board>(&kept).expect("read"), board);
    let other = kept.replace("console.record.role-changed", "error.busy.next");
    assert!(serde_json::from_str::<Board>(&other).is_err());
}

/// One cause of each row of the table of NTC-2.3.
/// The certificate of a company, which ends at [`now`].
fn company(level: CertificateLevel) -> Cause {
    Cause::CompanyCertificate { level, end: now() }
}

fn every_cause() -> Vec<Cause> {
    let name = || "ornis.local".to_owned();
    vec![
        Cause::BackupFailed,
        Cause::RestoreTestFailed,
        Cause::RescueUsed,
        Cause::NoAdministrator,
        certificate(CertificateLevel::Ending),
        company(CertificateLevel::Ending),
        company(CertificateLevel::LastThird),
        Cause::CertificateTerms,
        Cause::RowWithdrawn,
        Cause::NameTaken {
            name: name(),
            address: None,
        },
        Cause::NameTaken {
            name: name(),
            address: Some("192.168.1.40".into()),
        },
        Cause::PortTaken {
            port: 443,
            program: None,
        },
        Cause::PortTaken {
            port: 443,
            program: Some("nginx".into()),
        },
        Cause::NoAddress,
        Cause::NamesNotPublished,
        Cause::NamesAddressChanged {
            address: "192.168.1.77".into(),
        },
        Cause::PublicAddress {
            address: "2001:db8::7".into(),
        },
        disk(DiskLevel::AlmostFull),
        Cause::ClockMoved,
        Cause::SecondPasskey {
            person: person("person-1"),
        },
        Cause::SecondAdministrator,
        Cause::OutsideCopy,
        Cause::OutsideCopyStopped { since: now() },
        certificate(CertificateLevel::LastThird),
        Cause::BackupRoomLow,
        disk(DiskLevel::Low),
        Cause::NoDevice,
        Cause::NoVersionCheck,
        Cause::MemoryNearLimit { service: "ceyx".into() },
        Cause::UpgradeAvailable,
        Cause::ReviewAdministrators,
        Cause::BackupMissed { next: now() },
        Cause::RecordAltered { entry: 7 },
        roles_differ("person-2"),
        Cause::PasskeyRemoved {
            person: Person {
                issuer: "https://id.example.com".into(),
                subject: "person-2".into(),
            },
            name: "Ana".into(),
        },
        Cause::ManyAdministrators { count: 6 },
        Cause::AdministratorAbsent {
            person: person("person-2"),
            name: "Ana".into(),
        },
        Cause::AdministratorWaits {
            person: person("person-2"),
            name: "Ana".into(),
        },
        change_by("ana", Key::RECORD_ROLE_CHANGED),
        Cause::LocalCallTaken,
        Cause::BackupFolderAbsent {
            folder: "/backups".into(),
        },
        Cause::BackupNoneInFolder {
            folder: "/backups".into(),
        },
        Cause::RecoveryKeyTest,
        Cause::CheckCodeNotKept,
        Cause::RecoveryKeyChanged,
    ]
}

#[test]
fn ntc_2_1_ntc_2_2_and_ntc_2_3_every_cause_is_a_row_of_the_specification() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/reference/texts.md");
    let text = std::fs::read_to_string(path).expect("the texts of the specification are readable");
    let rows = text.lines().filter_map(|line| line.strip_prefix("| `notice."));
    let specified: BTreeMap<String, (String, String)> = rows
        .map(|row| {
            let cells: Vec<&str> = row.split('|').map(|cell| cell.trim().trim_matches('`')).collect();
            (
                format!("notice.{}", cells[0]),
                (cells[1].to_owned(), cells[2].to_owned()),
            )
        })
        .collect();
    let written: BTreeMap<String, (String, String)> = every_cause()
        .iter()
        .map(|cause| {
            let severity = if cause.severity() == Severity::Severe {
                "severe"
            } else {
                "attention"
            };
            let place = cause.place().identifier().to_owned();
            (cause.key().identifier().to_owned(), (severity.to_owned(), place))
        })
        .collect();
    assert_eq!(written.len(), 45);
    for (key, row) in written {
        assert_eq!(specified.get(&key), Some(&row), "{key}");
    }
}

#[test]
fn ntc_1_1_and_ntc_1_3_every_notice_of_the_catalog_has_a_cause_and_a_place() {
    let causes = every_cause();
    for key in Key::ALL.iter().filter(|key| key.identifier().starts_with("notice.")) {
        let cause = causes.iter().find(|cause| cause.key() == *key).expect("a cause");
        assert!(!cause.place().identifier().is_empty());
    }
}

#[test]
fn ntc_1_6_every_text_has_its_values_in_both_languages() {
    let catalogs = Catalogs::read().expect("the catalogs");
    let zone = Zone::named("America/Bogota").expect("a zone");
    for language in Language::all() {
        let catalog = catalogs.of(language).expect("a catalog");
        for cause in every_cause() {
            let text = catalog.render(&cause.message(&zone));
            assert!(!text.is_empty() && !text.contains('{'), "{language}: {text}");
        }
    }
    let missed = Cause::BackupMissed { next: now() }.message(&zone);
    let text = catalogs.of(Language::ENGLISH).expect("a catalog").render(&missed);
    assert!(
        text.ends_with("The next one: 2027-01-15 03:00 (America/Bogota)."),
        "{text}"
    );
}

#[test]
fn ntc_1_5_case_1_and_ntc_1_4_case_2_one_cause_is_one_notice_until_it_is_solved() {
    let mut board = Board::default();
    for night in 0..3 {
        board.happened(Cause::BackupFailed, 1, now() + Duration::from_secs(night * 86_400));
    }
    let seen = board.seen_by(&administrator());
    assert_eq!((seen.len(), seen[0].count, seen[0].since), (1, 3, now()));
    board.solved(&Cause::BackupFailed);
    assert!(board.seen_by(&administrator()).is_empty());
}

#[test]
fn ntc_1_8_case_1b_two_things_are_two_notices_and_one_solved_leaves_the_other() {
    let service = |service: &str| Cause::MemoryNearLimit {
        service: service.into(),
    };
    let folder = |folder: &str| Cause::BackupFolderAbsent { folder: folder.into() };
    let certificate = |name: &str| Cause::Certificate {
        name: name.into(),
        level: CertificateLevel::LastThird,
    };
    for (one, other) in [
        (
            Cause::PortTaken {
                port: 443,
                program: None,
            },
            Cause::PortTaken {
                port: 80,
                program: None,
            },
        ),
        (service("ceyx"), service("mergus")),
        (roles_differ("person-2"), roles_differ("person-3")),
        (folder("/one"), folder("/two")),
        (certificate("one.example"), certificate("two.example")),
    ] {
        let mut board = Board::default();
        for cause in [&one, &other, &one] {
            board.found(cause.clone(), now());
        }
        assert_eq!(board.seen_by(&administrator()).len(), 2, "{one:?}");
        board.solved(&one);
        let left = board.seen_by(&administrator());
        assert_eq!((left.len(), &left[0].cause), (1, &other));
    }
    // A person whose name changed is the same person.
    let mut board = Board::default();
    board.found(roles_differ("person-2"), now());
    let renamed = Cause::RolesDiffer {
        person: person("person-2"),
        name: "Eva".into(),
    };
    board.found(renamed.clone(), now());
    let seen = board.seen_by(&administrator());
    assert_eq!((seen.len(), &seen[0].cause), (1, &renamed));
}

#[test]
fn ntc_1_8_case_1c_a_certificate_near_its_end_is_one_notice_now_severe() {
    let mut board = Board::default();
    board.found(certificate(CertificateLevel::LastThird), now());
    board
        .close(&certificate(CertificateLevel::LastThird), &administrator())
        .expect("closed");
    board.found(certificate(CertificateLevel::Ending), now());
    let seen = board.seen_by(&administrator());
    assert_eq!((seen.len(), seen[0].cause.severity()), (1, Severity::Severe));
    board.solved(&certificate(CertificateLevel::LastThird));
    assert!(board.seen_by(&administrator()).is_empty());
}

#[test]
fn ntc_1_2_case_3_only_the_addressee_sees_a_notice() {
    let mut board = Board::default();
    board.found(Cause::ClockMoved, now());
    board.found(
        Cause::SecondPasskey {
            person: person("person-2"),
        },
        now(),
    );
    let kinds =
        |viewer: &Viewer| -> Vec<Key> { board.seen_by(viewer).iter().map(|notice| notice.cause.key()).collect() };
    assert_eq!(
        kinds(&viewer("person-3", &[Role::Reader, Role::Author, Role::Auditor])),
        []
    );
    assert_eq!(kinds(&administrator()), [Key::NOTICE_CLOCK_MOVED]);
    assert_eq!(
        kinds(&viewer("person-2", &[Role::Reader])),
        [Key::NOTICE_SECOND_PASSKEY]
    );
}

#[test]
fn ntc_1_4_case_4_a_severe_notice_cannot_be_closed() {
    let mut board = Board::default();
    for cause in every_cause() {
        board.found(cause.clone(), now());
        let closed = board.close(&cause, &administrator());
        assert_eq!(closed.is_ok(), cause.severity() == Severity::Attention, "{cause:?}");
        board.solved(&cause);
    }
    assert_eq!(board.close(&Cause::NoDevice, &administrator()), Err(CannotClose));
    board.found(Cause::NoDevice, now());
    assert_eq!(
        board.close(&Cause::NoDevice, &viewer("person-1", &[Role::Reader])),
        Err(CannotClose)
    );
}

#[test]
fn ntc_1_4_case_4b_a_closed_notice_opens_again_only_when_its_cause_returns() {
    let mut board = Board::default();
    let missed = |hours: u64| Cause::BackupMissed {
        next: now() + Duration::from_secs(hours * 3_600),
    };
    board.happened(missed(0), 1, now());
    board.close(&missed(0), &administrator()).expect("closed");
    board.happened(missed(24), 2, now());
    assert!(board.seen_by(&administrator()).is_empty());
    let kept = serde_json::to_value(&board).expect("JSON");
    assert_eq!(kept["notices"][0]["count"], 3);
    board.solved(&missed(48));
    board.happened(missed(48), 1, now());
    let seen = board.seen_by(&administrator());
    assert_eq!((seen.len(), seen[0].count, &seen[0].cause), (1, 1, &missed(48)));
}

#[test]
fn prc_8_2_the_severe_notice_of_a_disk_takes_the_place_of_the_other() {
    let mut board = Board::default();
    let level = |board: &Board| {
        board
            .seen_by(&administrator())
            .first()
            .map(|notice| notice.cause.severity())
    };
    board.found(disk(DiskLevel::Low), now());
    board.found(disk(DiskLevel::Low), now());
    assert_eq!(board.seen_by(&administrator())[0].count, 1);
    board.close(&disk(DiskLevel::Low), &administrator()).expect("closed");
    board.found(disk(DiskLevel::AlmostFull), now());
    assert_eq!(
        (level(&board), board.seen_by(&administrator()).len()),
        (Some(Severity::Severe), 1)
    );
    let other = Cause::DiskRoom {
        folder: "/backups".into(),
        level: DiskLevel::Low,
    };
    board.found(other, now());
    assert_eq!(board.seen_by(&administrator()).len(), 2);
    board.solved(&disk(DiskLevel::Low));
    assert_eq!(level(&board), Some(Severity::Attention));
}

#[test]
fn prc_8_2_a_disk_is_low_under_a_tenth_or_5_gb_and_almost_full_under_2_gb() {
    const GB: u64 = 1_000_000_000;
    for (free, total, level) in [
        (100 * GB, 1_000 * GB, None),
        (100 * GB - 1, 1_000 * GB, Some(DiskLevel::Low)),
        (5 * GB, 20 * GB, None),
        (5 * GB - 1, 20 * GB, Some(DiskLevel::Low)),
        (2 * GB, 20 * GB, Some(DiskLevel::Low)),
        (2 * GB - 1, 20 * GB, Some(DiskLevel::AlmostFull)),
        (0, 0, Some(DiskLevel::AlmostFull)),
        (u64::MAX, u64::MAX, None),
    ] {
        assert_eq!(disk_level(Room { free, total }), level, "{free} of {total}");
    }
}

#[test]
fn ntc_1_7_the_severe_notices_are_shown_to_anyone_when_nobody_can_sign_in() {
    let mut board = Board::default();
    for cause in every_cause() {
        board.found(cause, now());
    }
    assert!(board.without_sign_in(true).is_empty());
    let shown = board.without_sign_in(false);
    // Seventeen rows are severe; both levels of a disk, and of a certificate, are one notice, now
    // of attention.
    assert_eq!(shown.len(), 15);
    assert!(shown.iter().all(|notice| notice.cause.severity() == Severity::Severe));
}

fn letter(text: &str) -> Letter {
    Letter {
        subject: "Ornis".to_owned(),
        text: text.to_owned(),
    }
}

/// What every implementation of the door of mail keeps.
fn mail_conformance(mail: &dyn Mail) {
    assert_eq!(mail.send(&person("person-1"), &letter("A text.")), Ok(()));
}

#[test]
fn arc_2_2_every_mail_door_passes_the_same_suite() {
    mail_conformance(&MemoryMail::default());
}

#[test]
fn ntc_1_2_case_5_a_person_who_can_no_longer_sign_in_is_told_by_mail_once() {
    let mut board = Board::default();
    board.happened_for(person("removed"), Cause::NoAdministrator, now());
    board.happened_for(person("present"), Cause::NoAdministrator, now());
    board.found(Cause::NoAdministrator, now());
    let mail = MemoryMail::default();
    let send = |board: &mut Board| {
        let can_sign_in = |one: &Person| *one != person("removed");
        board.send(&mail, can_sign_in, |notice| letter(notice.cause.key().identifier()));
    };
    mail.fail(true);
    assert_eq!(mail.send(&person("removed"), &letter("x")), Err(MailError));
    send(&mut board);
    mail.fail(false);
    send(&mut board);
    send(&mut board);
    assert_eq!(mail.sent(), [(person("removed"), letter("notice.no-administrator"))]);
}

#[test]
fn ntc_1_9_case_1d_a_closed_notice_that_was_severe_is_closed_again() {
    let mut board = Board::default();
    let shown = |board: &Board| -> Vec<Key> {
        let seen = board.seen_by(&administrator());
        seen.iter().map(|notice| notice.cause.key()).collect()
    };
    board.found(disk(DiskLevel::Low), now());
    board.close(&disk(DiskLevel::Low), &administrator()).expect("closed");
    for _ in 0..2 {
        board.found(disk(DiskLevel::AlmostFull), now());
        assert_eq!(shown(&board), [Key::NOTICE_DISK_ALMOST_FULL]);
        let refused = board.close(&disk(DiskLevel::AlmostFull), &administrator());
        assert_eq!(refused, Err(CannotClose));
        board.found(disk(DiskLevel::Low), now());
        assert_eq!(shown(&board), []);
    }
    board.solved(&disk(DiskLevel::Low));
    board.found(disk(DiskLevel::Low), now());
    assert_eq!(shown(&board), [Key::NOTICE_DISK_LOW]);
    // One that nobody closed is shown when it goes down.
    board.found(disk(DiskLevel::AlmostFull), now());
    board.found(disk(DiskLevel::Low), now());
    assert_eq!(shown(&board), [Key::NOTICE_DISK_LOW]);
}

#[test]
fn ntc_1_9_case_1e_a_notice_is_mailed_once_more_when_it_becomes_severe() {
    use DiskLevel::{AlmostFull, Low};
    let keys = |mail: &MemoryMail| -> Vec<String> { mail.sent().into_iter().map(|(_, letter)| letter.text).collect() };
    let (low, full) = ("notice.disk-low", "notice.disk-almost-full");
    for (levels, close, expected) in [
        (&[Low, AlmostFull, Low, AlmostFull][..], false, vec![low, full]),
        (&[AlmostFull, Low, AlmostFull], false, vec![full]),
        // Closed as attention, it is mailed when it becomes severe.
        (&[Low, Low, AlmostFull, Low], true, vec![low, full]),
    ] {
        let mut board = Board::default();
        let mail = MemoryMail::default();
        for level in levels {
            board.happened_for(person("removed"), disk(*level), now());
            for _ in 0..2 {
                board.send(&mail, |_| false, |notice| letter(notice.cause.key().identifier()));
            }
            if close && *level == Low {
                board.close(&disk(Low), &viewer("removed", &[])).expect("closed");
            }
        }
        assert_eq!(keys(&mail), expected, "{levels:?}");
    }
}

#[test]
fn arc_2_5_case_7_the_notices_of_every_version_are_read_and_written_the_same() {
    let example = include_bytes!("../contract/examples/notices-1.json");
    let disk = SimulatedDisk::new();
    let file = FileName::new(NOTICES_FILE).expect("a file name");
    assert_eq!(Board::read(&disk), Ok(Board::default()));
    disk.write(&file, example).expect("written");
    let board = Board::read(&disk).expect("read");
    assert_eq!(board.seen_by(&administrator()).len(), 2);
    disk.remove(&file).expect("removed");
    board.keep(&disk).expect("kept");
    assert_eq!(disk.read(&file), Ok(Some(example.to_vec())));
}

#[test]
fn prc_7_4_every_cause_is_written_with_the_fields_of_the_schema() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../contract/notices-1.schema.json")).expect("JSON");
    let mut board = Board::default();
    for cause in every_cause() {
        board.found(cause, instant::read("2027-01-15T08:00:00.000Z").expect("an instant"));
    }
    let disk = SimulatedDisk::new();
    board.keep(&disk).expect("kept");
    assert_eq!(Board::read(&disk), Ok(board.clone()));
    let written = serde_json::to_value(&board).expect("JSON");
    let item = &schema["properties"]["notices"]["items"]["properties"];
    for notice in written["notices"].as_array().expect("a list") {
        for name in notice.as_object().expect("an object").keys() {
            assert!(item.get(name).is_some(), "{name}");
        }
        for name in notice["cause"].as_object().expect("an object").keys() {
            assert!(item["cause"]["properties"].get(name).is_some(), "{name}");
        }
    }
}

#[test]
fn net_3_6_the_notice_of_a_company_certificate_is_one_and_says_the_day_in_which_it_ends() {
    let mut board = Board::default();
    let administrator = administrator();
    for level in [CertificateLevel::LastThird, CertificateLevel::Ending] {
        board.found(company(level), now());
    }
    let seen = board.seen_by(&administrator);
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].count, seen[0].cause.severity()), (1, Severity::Severe));
    // The day is that of the zone of the computer.
    let day = |zone: &str| Zone::named(zone).expect("a zone").local(now()).0.to_string();
    for zone in ["UTC", "Asia/Tokyo"] {
        let message = seen[0].cause.message(&Zone::named(zone).expect("a zone"));
        let expected = Message::new(Key::NOTICE_CERTIFICATE_COMPANY_ENDING).with("date", day(zone));
        assert_eq!(message, expected);
    }
}
