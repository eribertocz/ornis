//! The backups, the seals and the address in the console (BKP-1.8, BKP-4, NET-2.4): what each page shows and what it changes.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::backup::{NotChosen, SimulatedVolumes, Unfinished, Volumes};
use ornis::disks::{Disks, SimulatedDisks, SystemDisks, Where};
use ornis::seals::{Copies, Kind, RunningSeals};
use ornis::state::State;
use ornis_clock::{Clock, HourOfDay, ManualClock, Zone};
use ornis_configuration::{Configuration, OutsideCopy};
use ornis_durable::{Disk, DiskError, Fault, FileName, Room, SimulatedDisk, SimulatedRoom};
use ornis_module::Layout;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Target};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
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

/// A change of the settings, confirmed up to its last step.
fn asks_for(bench: &Bench, folder: &str) -> support::Browser {
    let eva = bench.enter("eva");
    let asked = bench.give(&eva, SETTINGS, change(folder, 7, 4));
    assert_eq!(asked.status, 403, "{}", body(&asked));
    bench.world.rotating.computer.done();
    eva
}

/// The folders that were given the permission, with `again` before one that `ornis` used already, since the last time, in their order.
fn allowed(bench: &Bench) -> Vec<String> {
    let done = bench.world.rotating.computer.done().into_iter();
    done.filter_map(|done| done.strip_prefix("allow ").map(str::to_owned))
        .collect()
}

fn quoted(folder: &str) -> String {
    json!(folder).to_string()
}

/// The same for one that `ornis` used already.
fn again(folder: &str) -> String {
    format!("again {}", quoted(folder))
}

/// The folders of a disk whose room is seen only once its folder is allowed.
struct SeenLater(SimulatedVolumes, AtomicBool);

impl Volumes for SeenLater {
    fn folder(&self, chosen: &Path) -> Result<Arc<dyn Disk>, DiskError> {
        self.0.folder(chosen)
    }

    fn room(&self, chosen: &Path) -> Result<Room, DiskError> {
        if chosen == Path::new(OTHER) && !self.1.swap(true, Ordering::SeqCst) {
            return Err(DiskError::Missing);
        }
        self.0.room(chosen)
    }

    fn create(&self, chosen: &Path, name: &FileName) -> Result<Box<dyn Unfinished>, DiskError> {
        self.0.create(chosen, name)
    }
}

#[test]
fn bkp_1_8_a_folder_that_is_not_used_in_the_end_gives_the_permission_back() {
    let bench = Bench::new("gives-back");
    let computer = &bench.world.rotating.computer;
    computer
        .volumes
        .connect(OTHER, SimulatedDisk::new(), room(u64::MAX / 4));
    let in_use = bench.read(&bench.enter("eva"), "/api/1/backups/settings")["in_use"].clone();
    let both = [quoted(OTHER), format!("again {in_use}")];
    // The configuration is not written.
    let mut eva = asks_for(&bench, OTHER);
    bench.world.configuration.fault_at(0, Fault::Fail);
    let refused = bench.confirm(&mut eva, "eva").expect("no task");
    assert_eq!(refused["state"], "refused", "{refused}");
    assert_eq!(allowed(&bench), both);
    // Its room is seen only once it is allowed, and is too small.
    let backup = body(&bench.give(&eva, ("POST", "/api/1/backups"), None));
    bench.ended(&eva, backup["task"].as_str().expect("a task"));
    computer.volumes.connect(OTHER, SimulatedDisk::new(), room(1));
    let mut doors = bench.behind.backups.as_ref().expect("the backups").doors.clone();
    doors.volumes = Arc::new(SeenLater(computer.volumes.clone(), AtomicBool::new(false)));
    computer.done();
    assert!(matches!(doors.try_folder(Path::new(OTHER)), Err(NotChosen::NoRoom(_))));
    assert_eq!(allowed(&bench), both);
    // Where its room is seen before, no permission moves at all.
    assert!(doors.try_folder(Path::new(OTHER)).is_err());
    assert_eq!(allowed(&bench), Vec::<String>::new());
}

#[test]
fn adm_7_1_no_permission_of_a_folder_moves_while_a_task_runs() {
    let bench = Bench::new("moves-nothing");
    let computer = &bench.world.rotating.computer;
    computer
        .volumes
        .connect(OTHER, SimulatedDisk::new(), room(u64::MAX / 4));
    bench.folders.connect(OTHER, SimulatedDisk::new());
    let seals = (
        ("PUT", "/api/1/backups/seals"),
        json!({ "choice": "folder", "folder": OTHER }),
    );
    for (order, content) in [(SETTINGS, change(OTHER, 7, 4).expect("a change")), seals] {
        let mut eva = bench.enter("eva");
        assert_eq!(bench.give(&eva, order, Some(content)).status, 403);
        computer.done();
        let lock = FileName::new("lock").expect("a name");
        let held = bench.behind.engine.disk.lock(&lock).expect("the disk").expect("free");
        let refused = bench.confirm(&mut eva, "eva").expect("no task");
        assert_eq!(refused["problem"]["code"], "ORN_ADM_BUSY", "{refused}");
        assert_eq!(allowed(&bench), Vec::<String>::new(), "{order:?}");
        drop(held);
    }
}

#[test]
fn bkp_4_4_a_folder_of_the_seals_that_is_written_only_after_a_start_waits_for_it_and_another_gives_the_permission_back()
{
    let first = if cfg!(windows) { r"E:\first" } else { "/mnt/first" };
    let bench = Bench::new("seals-permission");
    let order = ("PUT", "/api/1/backups/seals");
    let choose = |folder: &str| {
        let mut eva = bench.enter("eva");
        bench.world.rotating.computer.done();
        let content = Some(json!({ "choice": "folder", "folder": folder }));
        bench
            .give_confirmed((&mut eva, "eva"), order, content)
            .expect("no task")
    };
    // A unit of Linux sees it and may not write in it yet.
    bench.folders.connect(first, SimulatedDisk::new());
    bench.folders.close(first, true);
    let done = choose(first);
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(allowed(&bench), [quoted(first)]);
    let eva = bench.enter("eva");
    let seals = bench.read(&eva, "/api/1/backups/seals");
    assert_eq!((&seals["path"], &seals["last"]), (&json!(first), &Value::Null));
    bench.folders.close(first, false);
    // Another one whose disk fails, and then a configuration that is not written: the folder in use has the last permission.
    let broken = SimulatedDisk::new();
    broken.fault_at(0, Fault::RefuseAfter(0));
    bench.folders.connect(OTHER, broken);
    assert_eq!(choose(OTHER)["state"], "refused");
    assert_eq!(allowed(&bench), [quoted(OTHER), again(first)]);
    bench.folders.connect(OTHER, SimulatedDisk::new());
    let mut eva = bench.enter("eva");
    let content = Some(json!({ "choice": "folder", "folder": OTHER }));
    assert_eq!(bench.give(&eva, order, content).status, 403);
    bench.world.rotating.computer.done();
    bench.world.configuration.fault_at(0, Fault::Fail);
    assert_eq!(bench.confirm(&mut eva, "eva").expect("no task")["state"], "refused");
    assert_eq!(allowed(&bench), [quoted(OTHER), again(first)]);
    assert_eq!(bench.read(&eva, "/api/1/backups/seals")["path"], first);
}

/// On a full disk, and where a file of the head says something else, as after a restore, no start helps; nor on Windows, which gives
/// a folder at once.
#[test]
fn bkp_4_4_what_no_start_helps_is_a_failure_and_the_folder_in_use_keeps_its_permission() {
    let bench = Bench::new("seals-no-start");
    let order = ("PUT", "/api/1/backups/seals");
    let first = if cfg!(windows) { r"E:\first" } else { "/mnt/first" };
    let choose = |folder: &str| {
        let mut eva = bench.enter("eva");
        bench.world.rotating.computer.done();
        let content = Some(json!({ "choice": "folder", "folder": folder }));
        bench
            .give_confirmed((&mut eva, "eva"), order, content)
            .expect("no task")
    };
    bench.folders.connect(first, SimulatedDisk::new());
    assert_eq!(choose(first)["state"], "done");
    let (full, other) = (SimulatedDisk::new(), SimulatedDisk::new());
    full.fault_at(0, Fault::TakeAfter(0));
    for entry in 0..50 {
        let name = FileName::new(&format!("head-{entry}.json")).expect("a name");
        other.write(&name, b"of another record").expect("written");
    }
    for disk in [full, other] {
        bench.folders.connect(OTHER, disk);
        assert_eq!(choose(OTHER)["state"], "refused");
        assert_eq!(allowed(&bench), [quoted(OTHER), again(first)]);
    }
    bench.folders.connect(OTHER, SimulatedDisk::new());
    bench.folders.close(OTHER, true);
    bench.folders.give_at_once();
    assert_eq!(choose(OTHER)["state"], "refused");
    assert_eq!(allowed(&bench), [quoted(OTHER), again(first)]);
}

/// The copy of the seals in [`OTHER`] while `ornis` runs, and starts again on the same state.
struct Following<'bench> {
    bench: &'bench Bench,
    clock: ManualClock,
    disk: SimulatedDisk,
}

impl Following<'_> {
    /// Start, and follow for some hours: whether it waits for another start.
    fn start(&self) -> bool {
        let copies = Some(Copies {
            doors: self.bench.behind.seals.as_ref().expect("the seals").doors.clone(),
            kind: Kind::Folder(OTHER.into()),
        });
        let zone = Zone::named("America/Bogota").expect("a zone");
        let hour = HourOfDay::parse("02:00").expect("an hour");
        let clock = Arc::new(self.clock.clone());
        let mut seals = RunningSeals::new(Some(OutsideCopy::Folder), copies, hour, clock);
        let mut state = State::open(Arc::new(self.disk.clone()), &self.clock).expect("the state");
        for _ in 0..4 {
            self.clock.advance(Duration::from_secs(2 * 60 * 60));
            for _ in 0..20 {
                seals.follow(&mut state, self.clock.now(), &zone);
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        seals.waits_for_a_start()
    }
}

/// A cut left the permission with another folder. What a start did not help is tried again only after a good copy.
#[test]
fn bkp_4_4_a_folder_of_the_seals_is_given_again_once_until_a_copy_is_good() {
    let bench = Bench::new("seals-repaired");
    let following = Following {
        bench: &bench,
        clock: ManualClock::at(bench.now()),
        disk: SimulatedDisk::new(),
    };
    bench.folders.connect(OTHER, SimulatedDisk::new());
    bench.folders.close(OTHER, true);
    assert!(following.start());
    assert_eq!(allowed(&bench), [again(OTHER)]);
    for _ in 0..2 {
        assert!(!following.start(), "it only reads, whatever starts");
        assert_eq!(allowed(&bench), Vec::<String>::new());
    }
    bench.folders.close(OTHER, false);
    assert!(!following.start());
    // The record goes on, and its head is another one.
    let entry = NewEntry {
        actor: Actor::ORNIS,
        action: Action::Backup,
        target: Target::new(),
        task: TaskIdentifier::draw(&SystemRandomness).expect("random"),
    };
    let record = bench.behind.engine.record.clone();
    record
        .lock()
        .expect("no panic")
        .append(&bench.clock, entry)
        .expect("written");
    bench.folders.close(OTHER, true);
    assert!(following.start(), "after a good one");
    assert_eq!(allowed(&bench), [again(OTHER)]);
}

#[test]
fn bkp_4_4_ornis_never_starts_again_for_a_disk_that_stays_full() {
    let bench = Bench::new("seals-full");
    let following = Following {
        bench: &bench,
        clock: ManualClock::at(bench.now()),
        disk: SimulatedDisk::new(),
    };
    let full = SimulatedDisk::new();
    full.fault_at(0, Fault::TakeAfter(0));
    bench.folders.connect(OTHER, full);
    for _ in 0..2 {
        assert!(!following.start());
        assert_eq!(allowed(&bench), Vec::<String>::new(), "no permission makes room");
    }
}
