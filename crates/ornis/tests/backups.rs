//! The backups of an installation of invented modules (BKP-1, BKP-3): each form of a backup, what is kept, what is deleted,
//! and every interruption and failure.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
#[path = "support/backups.rs"]
mod support;

use ornis::backup::{NotAllowed, NotMade, NotTested, told_of, told_of_test};
use ornis::network::Change;
use ornis_catalog::{Catalogs, ErrorKey, Key, Language};
use ornis_durable::{Disk, Fault, Room, SimulatedDisk, SimulatedRoom};
use ornis_notices::Cause;
use ornis_record::Actor;
use ornis_services::{Phase, Status};
use ornis_task::Failure;
use serde_json::{Value, json};
use std::path::Path;
use support::{CHOSEN, DAY, FIRST, World, commands, every_form, put, read, sheet};
use zeroize::Zeroizing;

fn without_a_pause(test: &str) -> World {
    World::new(
        test,
        vec![sheet("accipiter", commands("running")), sheet("ceyx", commands("both"))],
    )
}

/// The code of the failure of a backup.
fn code(made: &Result<ornis::backup::KeptBackup, NotMade>) -> Option<&'static str> {
    match made {
        Err(NotMade::Failed(Failure::Error(error))) => error.code(),
        Err(NotMade::Failed(Failure::NoRoom { code, .. })) => *code,
        _ => None,
    }
}

/// The item that the text of a failure names.
fn item(made: Result<ornis::backup::KeptBackup, NotMade>) -> String {
    let Err(NotMade::Failed(Failure::Error(error))) = made else {
        unreachable!("{made:?}")
    };
    let catalogs = Catalogs::read().expect("the catalogs");
    let english = Language::of_code("en").expect("English");
    let text = catalogs.of(english).expect("a catalog").render_error(&error).happened;
    let text = text
        .strip_prefix("The backup was not completed because of ")
        .expect("the text");
    text.trim_end_matches('.').to_owned()
}

#[test]
fn bkp_1_4_and_dlv_10_8_case_1_modules_that_work_while_they_run_need_no_pause() {
    let world = without_a_pause("no-pause");
    let backups = world.backups();
    assert!(!backups.doors.plan().expect("a plan").pauses());
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    let done = world.done();
    assert!(
        !done
            .iter()
            .any(|done| done.starts_with("stop") || done.starts_with("open")),
        "{done:?}"
    );
    assert_eq!(world.kept()["paused"], json!([]));
    assert_eq!(world.files(), [FIRST]);
}

#[test]
fn bkp_1_4_and_prc_7_8_cases_1_and_1c_the_pause_stops_in_order_and_starts_one_that_runs_for_ornis_only() {
    let world = every_form("pause");
    let backups = world.backups();
    assert!(backups.doors.plan().expect("a plan").pauses());
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    let expected = [
        "describe",
        "measure",
        "stop ornis-nucifraga",
        "stop ornis-ceyx",
        "stop ornis-accipiter",
        "empty accipiter",
        "open [\"accipiter\"]",
        "start ornis-accipiter",
        "start ornis-accipiter-backup",
        "stop ornis-accipiter",
        "open []",
        "empty ceyx",
        "copy ceyx",
        "empty nucifraga",
        "start ornis-nucifraga-backup",
        // Each left its copy: nothing more is needed of the services.
        "start ornis-accipiter",
        "start ornis-ceyx",
        "start ornis-nucifraga",
        "start ornis-accipiter-verify-backup",
        "start ornis-ceyx-verify-backup",
        "start ornis-nucifraga-verify-backup",
        "backup",
        "check",
        "clear",
        "settle-computer-keys",
    ];
    assert_eq!(world.done(), expected);
    assert_eq!(world.stopped(), Vec::<String>::new());
    assert_eq!(world.kept()["paused"], json!([]));
    assert!(read(&world.state, "hold.json").is_none());
}

/// Nothing else resumes what somebody stopped (PRC-3.2).
#[test]
fn bkp_1_4_a_service_that_somebody_stopped_stays_stopped() {
    let world = every_form("stopped");
    let ceyx = ornis_module::ServiceName::try_from("ornis-ceyx".to_owned()).expect("a name");
    world.manager.becomes(
        &ceyx,
        Status {
            phase: Phase::Stopped,
            exit: None,
        },
    );
    world.backups().make(&world.engine(), Actor::ORNIS).expect("made");
    assert_eq!(world.stopped(), ["ornis-ceyx"]);
}

/// The provider is on when it has settings: its own command writes its part while it runs.
#[test]
fn bkp_1_11_case_6g_the_provider_exports_its_data_while_it_runs() {
    let world = without_a_pause("provider");
    let settings = world.installation.layout().provider_settings();
    std::fs::create_dir_all(settings.parent().expect("a folder")).expect("made");
    std::fs::write(settings, "{}").expect("written");
    world.backups().make(&world.engine(), Actor::ORNIS).expect("made");
    let done = world.done();
    assert_eq!(done[2..4], ["empty provider", "start ornis-provider-export"]);
    assert_eq!(world.stopped(), Vec::<String>::new());
}

#[test]
fn bkp_1_9_what_is_known_has_the_form_of_its_schema_and_every_call_that_of_the_helper() {
    let world = every_form("schema");
    let read_schema = |text: &str| -> Value { serde_json::from_str(text).expect("JSON") };
    let kept = read_schema(include_str!("../contract/backups-1.schema.json"));
    let example = read_schema(include_str!("../contract/examples/backups-1.json"));
    assert!(schema::is_valid(&kept, &example));
    let known: ornis::backup::KeptBackups = serde_json::from_value(example.clone()).expect("read");
    assert_eq!(serde_json::to_value(known).expect("written"), example);
    let backups = world.backups();
    let made = backups.make(&world.engine(), Actor::ORNIS).expect("made");
    assert_eq!(backups.test(None), Ok(()));
    world.clock.advance(DAY);
    world.computer().failing.insert("ornis-ceyx-verify-backup".into());
    backups.make(&world.engine(), Actor::ORNIS).expect_err("failed");
    assert!(schema::is_valid(&kept, &world.kept()), "{}", world.kept());
    assert_eq!(world.kept()["backups"][0]["sha256"], made.sha256);
    for wrong in [
        json!({ "version": 2 }),
        json!({ "extra": 1 }),
        json!({ "folder": { "path": "/a" } }),
        json!({ "tested": 1 }),
    ] {
        let mut text = example.clone();
        for (key, value) in wrong.as_object().expect("an object") {
            text[key] = value.clone();
        }
        assert!(
            serde_json::from_value::<ornis::backup::KeptBackups>(text.clone()).is_err(),
            "{text}"
        );
        assert!(!schema::is_valid(&kept, &text), "{text}");
    }
    let request = read_schema(include_str!("../../ornis-backup-helper/contract/request-1.schema.json"));
    let messages = world.helper.messages.lock().expect("no panic");
    assert!(messages.len() > 10);
    for message in messages.iter() {
        assert!(schema::is_valid(&request, message), "{message}");
    }
}

#[test]
fn arc_1_3_every_answer_of_the_helper_is_read() {
    let answers = include_str!("../../ornis-backup-helper/contract/examples/answer-1.json");
    let answers: Vec<Value> = serde_json::from_str(answers).expect("JSON");
    for answer in answers {
        let read: Result<ornis::backup::Answer, _> = serde_json::from_value(answer.clone());
        let read = read.expect("read");
        // A recovery key may be in it: it is never shown (PRI-6).
        assert!(!format!("{read:?}").contains("AGE-SECRET"), "{answer}");
    }
}

#[test]
fn bkp_1_6_case_4_a_module_whose_copy_does_not_verify_makes_the_backup_fail_with_a_severe_notice() {
    let world = every_form("verify");
    let backups = world.backups();
    world.computer().failing.insert("ornis-ceyx-verify-backup".into());
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert_eq!(code(&made), Some("ORN_BKP_INCOMPLETE"));
    assert_eq!(told_of(&backups, &made), [Change::Happened(Cause::BackupFailed)]);
    assert_eq!(item(made), "ornis-ceyx-verify-backup");
    assert_eq!((world.files(), world.stopped()), (vec![], vec![]));
    assert!(world.computer().exchange.is_empty(), "no copy of a state stays");
    let kept = world.kept();
    assert_eq!(
        (&kept["backups"][0]["outcome"], &kept["backups"][0]["code"]),
        (&json!("failed"), &json!("ORN_BKP_INCOMPLETE"))
    );
    // The helper names the file.
    let refused = json!({ "reason": "content", "code": "ORN_BKP_INCOMPLETE", "item": "boards/a/link" });
    world.computer().failing.clear();
    world.computer().refused.insert("copy".into(), refused);
    assert_eq!(item(backups.make(&world.engine(), Actor::ORNIS)), "boards/a/link");
    // Its checksums, once it is written.
    world.computer().refused.clear();
    let wrong = json!({ "reason": "checksum", "code": "ORN_BKP_INCOMPLETE", "item": "ceyx/a" });
    world.computer().refused.insert("check".into(), wrong);
    assert_eq!(item(backups.make(&world.engine(), Actor::ORNIS)), "ceyx/a");
    assert_eq!(world.files(), Vec::<String>::new());
}

/// The helper says which module has more files than a manifest names; the good backup of before stays.
#[test]
fn bkp_2_10_case_6k_a_module_with_too_many_files_leaves_the_good_backups_untouched() {
    let world = without_a_pause("many");
    let good = world.backups().make(&world.engine(), Actor::ORNIS).expect("made");
    let before = world.files();
    let refused = json!({ "reason": "content", "code": "ORN_BKP_INCOMPLETE", "item": "ceyx" });
    world.computer().refused.insert("backup".into(), refused);
    assert_eq!(item(world.backups().make(&world.engine(), Actor::ORNIS)), "ceyx");
    assert_eq!(
        (world.files(), world.kept()["backups"][0]["outcome"].clone()),
        (before, json!("good"))
    );
    assert_eq!(world.kept()["backups"][0]["sha256"], json!(good.sha256));
}

/// A stream without its end was cut, and nothing of it is used (ARC-1.3).
#[test]
fn arc_1_3_and_bkp_1_6_a_stream_that_is_cut_leaves_no_backup() {
    let world = without_a_pause("cut");
    world.computer().is_cut = true;
    let made = world.backups().make(&world.engine(), Actor::ORNIS);
    assert_eq!(code(&made), Some("ORN_BKP_INCOMPLETE"));
    assert_eq!(world.files(), Vec::<String>::new());
}

#[test]
fn bkp_1_5_case_6_without_room_nothing_is_written_nor_stopped() {
    let world = every_form("room");
    let backups = world.backups();
    world.room.set(Ok(Room {
        free: 4_999,
        total: 200_000_000_000,
    }));
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert_eq!(code(&made), Some("ORN_BKP_SPACE"));
    assert_eq!(world.kept()["backups"][0]["code"], "ORN_BKP_SPACE");
    assert_eq!(world.done(), ["describe", "measure"]);
    assert_eq!(told_of(&backups, &made), [Change::Happened(Cause::BackupFailed)]);
    // Where the copies go, too; and on one disk, room for both.
    world.room.set(Ok(support::PLENTY));
    world.exchange.set(Ok(Room { free: 4_999, total: 1 }));
    assert_eq!(
        code(&backups.make(&world.engine(), Actor::ORNIS)),
        Some("ORN_BKP_SPACE")
    );
    let one = Room {
        free: 9_999,
        total: 100_000,
    };
    world.room.set(Ok(one));
    world.exchange.set(Ok(one));
    assert_eq!(
        code(&backups.make(&world.engine(), Actor::ORNIS)),
        Some("ORN_BKP_SPACE")
    );
    // Room for this one, and not for three more.
    let few = Room {
        free: 10_001,
        total: 100_000,
    };
    world.room.set(Ok(few));
    world.exchange.set(Ok(few));
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert!(
        told_of(&backups, &made).contains(&Change::Found(Cause::BackupRoomLow)),
        "{made:?}"
    );
    world.room.set(Ok(support::PLENTY));
    assert!(told_of(&backups, &made).contains(&Change::Solved(Cause::BackupRoomLow)));
}

#[test]
fn bkp_1_1_case_6b_seven_nights_that_fail_delete_nothing_and_the_next_good_one_does() {
    let world = without_a_pause("nights");
    let backups = world.backups_keeping(7, 0);
    for _ in 0..7 {
        backups.make(&world.engine(), Actor::ORNIS).expect("made");
        world.clock.advance(DAY);
    }
    let good = world.files();
    assert_eq!(good.len(), 7);
    world.computer().failing.insert("ornis-ceyx-backup".into());
    for _ in 0..7 {
        backups.make(&world.engine(), Actor::ORNIS).expect_err("failed");
        world.clock.advance(DAY);
    }
    assert_eq!(world.files(), good);
    assert_eq!(world.kept()["backups"].as_array().map(Vec::len), Some(14));
    world.computer().failing.clear();
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    let left = world.files();
    assert_eq!((left.len(), &left[..6]), (7, &good[1..]));
    assert_eq!(
        world.kept()["backups"].as_array().map(Vec::len),
        Some(7),
        "the failed ones go too"
    );
}

#[test]
fn bkp_1_9_case_6f_only_a_file_that_the_list_names_with_its_content_is_deleted() {
    let world = without_a_pause("foreign");
    let backups = world.backups_keeping(1, 0);
    let first = backups.make(&world.engine(), Actor::ORNIS).expect("made");
    world.clock.advance(DAY);
    let second = backups.make(&world.engine(), Actor::ORNIS).expect("made");
    assert_eq!(world.files().len(), 1, "the first one is gone");
    let name = second.file().expect("a name").as_str().to_owned();
    // One of another installation, and another content in the place of ours.
    put(&world.disk, first.file().expect("a name").as_str(), b"of another");
    put(&world.disk, &name, b"replaced");
    world.clock.advance(DAY);
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    assert_eq!(world.files().len(), 3);
    assert_eq!(read(&world.disk, &name).as_deref(), Some(&b"replaced"[..]));
    assert_eq!(read(&world.disk, FIRST).as_deref(), Some(&b"of another"[..]));
}

#[test]
fn bkp_1_7_case_6c_a_disk_taken_out_and_connected_again_is_used_without_starting_anything() {
    let world = every_form("taken-out");
    let backups = world.backups();
    world.volumes.take_out(Path::new(CHOSEN));
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert_eq!(code(&made), Some("ORN_BKP_FOLDER_ABSENT"));
    let absent = Cause::BackupFolderAbsent { folder: CHOSEN.into() };
    assert_eq!(told_of(&backups, &made), [Change::Happened(absent.clone())]);
    assert_eq!(
        world.done(),
        Vec::<String>::new(),
        "nothing stops, and nothing is written elsewhere"
    );
    world.volumes.connect(CHOSEN, world.disk.clone(), world.room.clone());
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert!(told_of(&backups, &made).contains(&Change::Solved(absent)), "{made:?}");
}

#[test]
fn bkp_1_7_and_bkp_1_10_cases_6d_and_6e_another_disk_in_the_same_place_is_never_written() {
    let world = every_form("another-disk");
    let backups = world.backups();
    let of_another = SimulatedDisk::new();
    put(&of_another, FIRST, b"of another installation");
    let markers = [
        None,
        Some(json!({ "version": 1, "identifier": "ffeeddccbbaa99887766554433221100" })),
        Some(json!({ "version": 2, "identifier": "00112233445566778899aabbccddeeff" })),
    ];
    for marker in markers {
        if let Some(marker) = &marker {
            put(&of_another, "ornis-folder.json", marker.to_string().as_bytes());
        }
        world
            .volumes
            .connect(CHOSEN, of_another.clone(), SimulatedRoom::new(support::PLENTY));
        let calls = of_another.calls();
        let made = backups.make(&world.engine(), Actor::ORNIS);
        assert_eq!(code(&made), Some("ORN_BKP_FOLDER_ABSENT"), "{marker:?}");
        assert_eq!(of_another.calls(), calls, "nothing of it changes");
    }
}

#[test]
fn bkp_2_8_case_6h_no_backup_is_made_nor_told_before_a_person_confirmed_the_key() {
    let world = every_form("unconfirmed");
    let backups = world.backups();
    world.computer().is_unconfirmed = true;
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert_eq!(made, Err(NotMade::NotReady));
    assert_eq!(told_of(&backups, &made), []);
    assert_eq!(
        (world.done(), world.kept()["backups"].clone()),
        (vec!["describe".into()], json!([]))
    );
}

#[test]
fn bkp_1_8_case_15b_another_folder_keeps_the_earlier_backups_and_asks_for_one() {
    let world = without_a_pause("another-folder");
    let backups = world.backups_keeping(1, 0);
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    let earlier = world.files();
    let (other, room) = (SimulatedDisk::new(), SimulatedRoom::new(support::PLENTY));
    world.volumes.connect("/mnt/other", other.clone(), room);
    let marker = json!({ "version": 1, "identifier": "a".repeat(32) });
    put(&other, "ornis-folder.json", marker.to_string().as_bytes());
    let mut kept = world.kept();
    kept["folder"] = json!({ "path": "/mnt/other", "identifier": "a".repeat(32) });
    put(&world.state, "backups.json", kept.to_string().as_bytes());
    let backups = world.backups_keeping(1, 0);
    assert_eq!(
        backups.doors.kept.now().folder_without_any().as_deref(),
        Some("/mnt/other")
    );
    for _ in 0..2 {
        world.clock.advance(DAY);
        backups.make(&world.engine(), Actor::ORNIS).expect("made");
    }
    assert_eq!(backups.doors.kept.now().folder_without_any(), None);
    assert_eq!(world.files(), earlier, "neither moved nor deleted");
    assert_eq!(
        other.files().expect("read").len(),
        2,
        "its own file and the last backup"
    );
}

#[test]
fn bkp_1_8_and_prc_5_2_cases_22k_to_22m_the_refusal_of_a_folder_has_its_own_next_step() {
    let world = without_a_pause("choosing");
    let doors = world.backups().doors;
    let chosen = Path::new("/mnt/new");
    assert_eq!(doors.allow(chosen), Ok(None));
    world.computer().folder = Some(json!({ "keeps_owners": false }));
    assert_eq!(doors.allow(chosen), Ok(Some(Key::FOLDER_NO_OWNERS)));
    for (reason, next) in [
        ("folder-refused", None),
        ("folder-no-owners", Some(Key::FOLDER_REFUSED_NO_OWNERS)),
        ("folder-fat32", Some(Key::FOLDER_REFUSED_FAT32)),
        ("folder-not-mounted-at-start", Some(Key::FOLDER_REFUSED_NOT_MOUNTED)),
    ] {
        world.computer().folder =
            Some(json!({ "outcome": "refused", "reason": reason, "code": "ORN_PRC_FOLDER_REFUSED" }));
        let Err(NotAllowed::Refused(error, found)) = doors.allow(chosen) else {
            unreachable!("{reason}")
        };
        assert_eq!((error.key(), found), (ErrorKey::FOLDER_REFUSED, next));
    }
    assert_eq!(world.kept()["folder"]["path"], CHOSEN, "nothing changed");
}

#[test]
fn bkp_3_1_case_5_the_test_starts_no_module_and_leaves_no_copy() {
    let world = every_form("test");
    let backups = world.backups();
    assert_eq!(backups.test(None), Err(NotTested::NoBackup));
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    world.done();
    assert_eq!(backups.test(None), Ok(()));
    let expected = [
        "check",
        "open",
        "start ornis-accipiter-verify-backup",
        "start ornis-ceyx-verify-backup",
        "start ornis-nucifraga-verify-backup",
        "clear",
    ];
    assert_eq!(world.done(), expected);
    assert!(world.computer().exchange.is_empty());
    assert_eq!(world.kept()["tested"]["outcome"], "good");
    assert_eq!(world.kept()["tested"]["backup"], "2026-12-26T07:30:00Z");
}

#[test]
fn bkp_3_3_a_test_that_fails_is_told_and_one_without_room_does_not_begin() {
    let world = every_form("test-fails");
    let backups = world.backups();
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    world.computer().failing.insert("ornis-ceyx-verify-backup".into());
    let tested = backups.test(None);
    let Err(NotTested::Failed(Failure::Error(error))) = &tested else {
        unreachable!("{tested:?}")
    };
    assert_eq!(
        (error.key(), error.code()),
        (ErrorKey::BACKUP_TEST, Some("ORN_BKP_TEST_FAILED"))
    );
    assert_eq!(
        told_of_test(&tested, false),
        [Change::Happened(Cause::RestoreTestFailed)]
    );
    assert!(world.computer().exchange.is_empty());
    assert_eq!(world.kept()["tested"]["outcome"], "failed");
    world.computer().failing.clear();
    world.exchange.set(Ok(Room { free: 10, total: 1 }));
    world.done();
    let tested = backups.test(None);
    assert!(
        matches!(&tested, Err(NotTested::Failed(Failure::NoRoom { code, .. })) if *code == Some("ORN_BKP_SPACE")),
        "{tested:?}"
    );
    assert_eq!(world.done(), ["clear"]);
    // One bit of the file is another.
    world.exchange.set(Ok(support::OF_THE_STATE));
    let mut bytes = read(&world.disk, FIRST).expect("the backup");
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    put(&world.disk, FIRST, &bytes);
    assert_eq!(
        told_of_test(&backups.test(None), false),
        [Change::Happened(Cause::RestoreTestFailed)]
    );
}

#[test]
fn bkp_3_2_the_recovery_key_that_a_person_typed_opens_the_backup_and_is_kept_nowhere() {
    let world = every_form("recovery");
    let backups = world.backups();
    backups.make(&world.engine(), Actor::ORNIS).expect("made");
    let key = world.helper.recovery.expose();
    let tested = backups.test(Some(&key));
    assert_eq!(
        told_of_test(&tested, true),
        [
            Change::Solved(Cause::RestoreTestFailed),
            Change::Solved(Cause::RecoveryKeyTest)
        ]
    );
    for (name, _) in world.state.files().expect("read") {
        let content = String::from_utf8_lossy(&read(&world.state, name.as_str()).expect("there")).into_owned();
        assert!(!content.contains(key.as_str()), "{}", name.as_str());
    }
    // Another key says nothing of the backup.
    let before = world.kept();
    let other = ornis_backup::RecoveryKey::generate().expose();
    for wrong in [other, Zeroizing::new("AGE".to_owned())] {
        let tested = backups.test(Some(&wrong));
        assert_eq!(
            (&tested, told_of_test(&tested, true)),
            (&Err(NotTested::WrongKey), vec![])
        );
    }
    assert_eq!(world.kept(), before);
}

/// Case 18 of `processes.md`.
#[test]
fn prc_8_3_case_18_a_disk_that_fills_up_during_the_backup_undoes_it() {
    let world = every_form("filled");
    let backups = world.backups();
    world.disk.fault_at(1, Fault::FillAfter(100));
    let made = backups.make(&world.engine(), Actor::ORNIS);
    assert_eq!(world.kept()["backups"][0]["code"], "ORN_BKP_SPACE", "{made:?}");
    assert_eq!(told_of(&backups, &made), [Change::Happened(Cause::BackupFailed)]);
    assert_eq!((world.stopped(), world.files()), (vec![], vec![]));
}
