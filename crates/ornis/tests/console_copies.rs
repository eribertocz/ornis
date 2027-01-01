//! The backups, the seals and the address in the console (BKP-1.8, BKP-4, NET-2.4): what each page shows and what it changes.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::disks::{Disks, SimulatedDisks, SystemDisks, Where};
use ornis::seals::RunningSeals;
use ornis_clock::{HourOfDay, Zone};
use ornis_configuration::{Configuration, OutsideCopy};
use ornis_durable::{Room, SimulatedDisk, SimulatedRoom};
use ornis_module::Layout;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use support::{Bench, body};

/// A folder of another disk, of the system where the test runs.
const OTHER: &str = if cfg!(windows) { r"E:\copies" } else { "/mnt/other" };
const MEGA: u64 = 1_000_000;

fn change(folder: &str, daily: u32, weekly: u32) -> Option<Value> {
    Some(json!({ "folder": folder, "daily": daily, "weekly": weekly }))
}

/// A disk with `free` bytes.
fn room(free: u64) -> SimulatedRoom {
    SimulatedRoom::new(Room { free, total: u64::MAX })
}

const SETTINGS: (&str, &str) = ("PUT", "/api/1/backups/settings");

#[test]
fn bkp_1_8_case_15b_fewer_backups_are_confirmed_and_more_are_not() {
    let bench = Bench::new("fewer");
    let mut eva = bench.enter("eva");
    let settings = bench.read(&eva, "/api/1/backups/settings");
    let in_use = settings["in_use"].as_str().expect("a folder").to_owned();
    assert_eq!(settings["folders"][0]["path"], in_use.as_str());
    assert!(
        settings["check_code"]["fingerprint"]
            .as_str()
            .is_some_and(|code| code.len() == 95)
    );
    let (daily, weekly) = (
        settings["keep"]["daily"].as_u64().expect("7"),
        settings["keep"]["weekly"].as_u64().expect("4"),
    );
    let (daily, weekly) = (
        u32::try_from(daily).expect("small"),
        u32::try_from(weekly).expect("small"),
    );
    let since = bench.last_entry();
    assert_eq!(
        bench.give(&eva, SETTINGS, change(&in_use, daily + 1, weekly)).status,
        204
    );
    assert_eq!(bench.actions(since), ["setting.changed"]);
    let done = bench
        .give_confirmed((&mut eva, "eva"), SETTINGS, change(&in_use, 1, 0))
        .expect("no task");
    assert_eq!(
        (&done["state"], &done["parameters"]),
        (&json!("done"), &json!({})),
        "{done}"
    );
    assert_eq!(
        bench.read(&eva, "/api/1/backups")["keep"],
        json!({ "daily": 1, "weekly": 0 })
    );
    let written = Configuration::of_folder(&bench.world.configuration)
        .expect("valid")
        .backup;
    assert_eq!((written.daily_kept, written.weekly_kept), (1, 0));
    for wrong in [
        change(&in_use, 0, 1),
        change(&in_use, 32, 1),
        change(&in_use, 1, 53),
        Some(json!({ "folder": in_use })),
    ] {
        assert_eq!(bench.give(&eva, SETTINGS, wrong).status, 400);
    }
    assert_eq!(
        bench.read(&eva, "/api/1/backups/settings/deleted?daily=1&weekly=0")["count"],
        0
    );
    for wrong in ["", "?daily=1", "?daily=x&weekly=1", "?daily=0&weekly=1"] {
        assert_eq!(
            bench
                .ask(&eva, &format!("/api/1/backups/settings/deleted{wrong}"))
                .status,
            400,
            "{wrong}"
        );
    }
}

#[test]
fn bkp_1_8_case_15b_another_folder_is_used_at_once_and_one_without_room_is_refused() {
    let bench = Bench::new("other-folder");
    let mut eva = bench.enter("eva");
    let task = body(&bench.give(&eva, ("POST", "/api/1/backups"), None))["task"]
        .as_str()
        .expect("a task")
        .to_owned();
    assert_eq!(bench.ended(&eva, &task)["state"], "finished");
    let before = bench.read(&eva, "/api/1/backups/settings");
    let volumes = &bench.world.rotating.computer.volumes;
    volumes.connect(OTHER, SimulatedDisk::new(), room(1));
    let refused = bench
        .give_confirmed((&mut eva, "eva"), SETTINGS, change(OTHER, 7, 4))
        .expect("no task");
    assert_eq!(
        (&refused["state"], &refused["problem"]["code"]),
        (&json!("refused"), &json!("ORN_BKP_SPACE")),
        "{refused}"
    );
    assert_eq!(
        bench.read(&eva, "/api/1/backups/settings")["in_use"],
        before["in_use"],
        "nothing changed"
    );
    volumes.connect(OTHER, SimulatedDisk::new(), room(u64::MAX / 4));
    let done = bench
        .give_confirmed((&mut eva, "eva"), SETTINGS, change(OTHER, 7, 4))
        .expect("no task");
    assert_eq!(
        (&done["state"], &done["parameters"]["folder"]),
        (&json!("done"), &json!(OTHER)),
        "{done}"
    );
    let after = bench.read(&eva, "/api/1/backups/settings");
    assert_eq!(
        (&after["in_use"], &after["earlier"][0]["place"]),
        (&json!(OTHER), &before["in_use"])
    );
    assert_eq!(
        Configuration::of_folder(&bench.world.configuration)
            .expect("valid")
            .backup
            .folder
            .as_deref(),
        Some(Path::new(OTHER))
    );
}

#[test]
fn bkp_4_4_and_bkp_4_7_the_outside_copy_goes_to_a_folder_and_is_turned_off() {
    let bench = Bench::new("seals");
    let mut eva = bench.enter("eva");
    let order = ("PUT", "/api/1/backups/seals");
    bench.disks.connect(OTHER, Where::Disk, MEGA);
    let seals = bench.read(&eva, "/api/1/backups/seals");
    assert_eq!(
        (&seals["choice"], &seals["folders"][0]["path"]),
        (&json!("off"), &json!(OTHER))
    );
    for wrong in [
        json!({ "choice": "folder", "folder": null }),
        json!({ "choice": "other", "folder": null }),
    ] {
        assert_eq!(bench.give(&eva, order, Some(wrong)).status, 400);
    }
    bench.folders.connect(OTHER, SimulatedDisk::new());
    let folder = Some(json!({ "choice": "folder", "folder": OTHER }));
    let done = bench.give_confirmed((&mut eva, "eva"), order, folder).expect("no task");
    assert_eq!(
        (&done["state"], &done["parameters"]["choice"]),
        (&json!("done"), &json!("folder")),
        "{done}"
    );
    // Its first copy is of now, as the file has it, also after `ornis` starts again (BKP-4.7, case 16c).
    let kept = bench.read(&eva, "/api/1/backups/seals")["last"].clone();
    assert!(kept.is_string(), "{kept}");
    bench.settle();
    let seals = bench.read(&eva, "/api/1/backups/seals");
    assert_eq!((&seals["choice"], &seals["path"]), (&json!("folder"), &json!(OTHER)));
    assert_eq!(bench.read(&eva, "/api/1/backups")["seals"]["state"], "on");
    let off = Some(json!({ "choice": "off", "folder": null }));
    let done = bench.give_confirmed((&mut eva, "eva"), order, off).expect("no task");
    assert_eq!(done["state"], "done");
    assert_eq!(bench.read(&eva, "/api/1/backups")["seals"]["state"], "not_wanted");
}

/// What every implementation does (ARC-2.2): the disks are whole paths, each once, whose room and place it says.
fn conforms(disks: &dyn Disks) {
    let connected = disks.connected();
    let mut once = connected.clone();
    once.dedup();
    assert_eq!(once, connected);
    for disk in connected {
        assert!(disk.is_absolute() && disks.free(&disk).is_some(), "{disk:?}");
    }
    assert_eq!(disks.free(&PathBuf::from("/absent/folder/of/nobody")), None);
}

#[test]
fn arc_2_2_the_disks_of_this_computer_and_those_of_the_tests_conform() {
    let simulated = SimulatedDisks::default();
    simulated.connect(std::env::temp_dir(), Where::Disk, MEGA);
    conforms(&simulated);
    let folder = std::env::temp_dir().join("ornis-disks");
    let layout = if cfg!(windows) {
        Layout::windows(&folder, &folder)
    } else {
        Layout::linux(&folder)
    };
    conforms(&SystemDisks(layout));
}

#[test]
fn net_2_4_and_net_1_6_the_address_says_who_opens_it_and_the_opening_is_asked_of_the_program() {
    let bench = Bench::new("address");
    support::certify(&bench);
    let mut eva = bench.enter("eva");
    let address = bench.read(&eva, "/api/1/address");
    assert_eq!(
        (
            &address["devices"],
            &address["root"],
            &address["internet"],
            &address["arrived"]
        ),
        (
            &json!("only_this_computer"),
            &Value::Null,
            &json!("closed"),
            &json!(false)
        )
    );
    assert_eq!(address["certificate"]["state"], "current");
    let order = ("POST", "/api/1/address/devices");
    let task = bench
        .give_confirmed((&mut eva, "eva"), order, None)
        .expect_err("a task");
    let state = bench.read(&eva, &format!("/api/1/tasks/{task}"));
    assert_eq!(
        (&state["state"], &state["kind"]),
        (&json!("running"), &json!("devices"))
    );
    // Nothing else begins until the program does it.
    let refused = bench.give(&eva, ("POST", "/api/1/backups"), None);
    assert_eq!((refused.status, &body(&refused)["task"]["task"]), (409, &json!(task)));
}

#[test]
fn prc_5_2_cases_22k_to_22m_a_refused_folder_says_its_own_step() {
    let bench = Bench::new("refused-folder");
    let mut eva = bench.enter("eva");
    bench.disks.connect(OTHER, Where::Disk, MEGA);
    bench.folders.connect(OTHER, SimulatedDisk::new());
    let seals = Some(json!({ "choice": "folder", "folder": OTHER }));
    for (reason, step) in [
        ("folder-refused", Value::Null),
        ("folder-no-owners", json!("error.folder-refused.next.no-owners")),
        ("folder-fat32", json!("error.folder-refused.next.fat32")),
        (
            "folder-not-mounted-at-start",
            json!("error.folder-refused.next.not-mounted-at-start"),
        ),
    ] {
        bench.world.rotating.computer.computer().folder =
            Some(json!({ "outcome": "refused", "reason": reason, "code": "ORN_PRC_FOLDER_REFUSED" }));
        let orders = [
            (SETTINGS, change(OTHER, 7, 4)),
            (("PUT", "/api/1/backups/seals"), seals.clone()),
        ];
        for (order, content) in orders {
            let refused = bench
                .give_confirmed((&mut eva, "eva"), order, content)
                .expect("no task");
            let problem = &refused["problem"];
            assert_eq!(
                (&problem["code"], &problem["text"], &problem["next"]),
                (&json!("ORN_PRC_FOLDER_REFUSED"), &json!("error.folder-refused"), &step),
                "{reason}: {refused}"
            );
        }
    }
}

#[test]
fn bkp_4_2_and_bkp_4_7_case_16c_the_recommended_choice_has_two_services_and_the_last_copy_is_remembered() {
    let bench = Bench::new("seals-default");
    let mut eva = bench.enter("eva");
    let services = Some(json!({ "choice": "services", "folder": null }));
    let order = ("PUT", "/api/1/backups/seals");
    assert!(bench.stamping.asked().is_empty(), "nobody chose it");
    let refused = bench
        .give_confirmed((&mut eva, "eva"), order, services)
        .expect("no task");
    // Nobody answers in this test: both were asked, and nothing was turned on.
    assert_eq!(refused["problem"]["code"], "ORN_BKP_SEALS_UNREACHABLE", "{refused}");
    assert_eq!(
        bench.stamping.asked(),
        ["http://timestamp.digicert.com", "http://timestamp.sectigo.com"]
    );
    assert_eq!(bench.read(&eva, "/api/1/backups/seals")["last"], Value::Null);
    bench.disks.connect(OTHER, Where::Disk, MEGA);
    bench.folders.connect(OTHER, SimulatedDisk::new());
    let folder = Some(json!({ "choice": "folder", "folder": OTHER }));
    bench.give_confirmed((&mut eva, "eva"), order, folder).expect("no task");
    let kept = bench.read(&eva, "/api/1/backups/seals")["last"].clone();
    assert!(kept.is_string());
    bench.settle();
    assert_eq!(bench.read(&eva, "/api/1/backups/seals")["last"], kept);
    // Another start reads it again: it is in `schedule.json`.
    let mut state = bench.state.lock().expect("no panic");
    let (zone, hour) = (Zone::named("America/Bogota"), HourOfDay::parse("02:00"));
    let copies = bench.behind.seals.as_ref().expect("the seals").in_use.now();
    let clock = Arc::new(bench.clock.clone());
    let mut again = RunningSeals::new(Some(OutsideCopy::Folder), copies, hour.expect("an hour"), clock);
    assert_eq!(again.in_use().last(), None);
    again.follow(&mut state, bench.now(), &zone.expect("a zone"));
    assert!(again.in_use().last().is_some());
}
