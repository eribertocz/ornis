//! What a clock that was ahead, a disk that was pulled out, a cleaning that fails or a folder that is not there do to the
//! next backups (BKP-1): nothing that a person has to repair.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/backups.rs"]
mod support;

use ornis::backup::{NotMade, RunningBackups, UNFINISHED};
use ornis::state::State;
use ornis_clock::{Clock, FixedClock, HourOfDay, Zone};
use ornis_durable::{Disk, Fault, FileName, Room, SimulatedDisk, SimulatedRoom};
use ornis_module::ServiceName;
use ornis_notices::{Cause, Person, Role, Viewer};
use ornis_record::{Action, Actor, NewEntry, Outcome, Record, Target};
use ornis_services::{Phase, ServiceManager, Status, SystemFault};
use ornis_task::Failure;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};
use support::{CHOSEN, DAY, NOW, World, commands, every_form, put, read, sheet};

fn without_a_pause(test: &str) -> World {
    World::new(test, vec![sheet("ceyx", commands("both"))])
}

/// The outcome of each backup that the list names, by its day.
fn outcomes(world: &World) -> Vec<(String, String)> {
    let kept = world.kept();
    let text = |value: &Value| value.as_str().expect("text").to_owned();
    let all = kept["backups"].as_array().expect("a list").iter();
    all.map(|one| (text(&one["instant"])[..10].to_owned(), text(&one["outcome"])))
        .collect()
}

fn named(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(day, outcome): &(&str, &str)| ((*day).to_owned(), (*outcome).to_owned());
    pairs.iter().map(own).collect()
}

#[test]
fn bkp_1_1_case_1b_a_clock_that_was_ahead_neither_deletes_the_new_backup_nor_keeps_the_old_ones() {
    let world = without_a_pause("ahead");
    let make = || world.backups_keeping(1, 0).make(&world.engine(), Actor::ORNIS);
    let at = |day: u64| {
        let instant = FixedClock::at_unix_seconds(NOW).now() + Duration::from_secs(day * 86_400);
        world.clock.move_system_clock(instant);
    };
    make().expect("made");
    at(30);
    make().expect("made ahead");
    at(31);
    world.computer().failing.insert("ornis-ceyx-backup".into());
    make().expect_err("failed ahead");
    world.computer().failing.clear();
    // The clock is right again.
    for (day, date) in [(1, "2026-12-27"), (2, "2026-12-28")] {
        at(day);
        let made = make().expect("made");
        assert_eq!(made.instant.written()[..10], *date, "the new one is what it says");
        let expected = [("2027-01-25", "good"), ("2027-01-26", "failed"), (date, "good")];
        assert_eq!(outcomes(&world), named(&expected));
        assert_eq!(world.files().len(), 2);
    }
    // Once their date passed they are as any other.
    at(40);
    make().expect("made");
    assert_eq!(outcomes(&world), named(&[("2027-02-04", "good")]));
}

#[test]
fn bkp_1_5_what_a_pulled_disk_keeps_of_a_backup_goes_before_the_room_is_measured() {
    let world = without_a_pause("partial");
    put(&world.disk, UNFINISHED, &[7; 90_000]);
    let full = Room {
        free: 10,
        total: 100_000,
    };
    world.room.set(Ok(full));
    let made = world.backups().make(&world.engine(), Actor::ORNIS);
    let no_room = matches!(&made, Err(NotMade::Failed(Failure::NoRoom { .. })));
    assert!(no_room, "the simulated room does not grow: {made:?}");
    assert_eq!(world.files(), Vec::<String>::new());
    // On another disk with its place nothing is deleted.
    let other = SimulatedDisk::new();
    put(&other, UNFINISHED, b"of another");
    world.volumes.connect(CHOSEN, other.clone(), world.room.clone());
    world.backups().make(&world.engine(), Actor::ORNIS).expect_err("absent");
    assert!(read(&other, UNFINISHED).is_some());
}

#[test]
fn bkp_1_4_case_1c_a_cleaning_that_fails_keeps_nothing_stopped_and_is_tried_again() {
    let world = every_form("cleaning");
    let refused = || json!({ "reason": "system", "code": null });
    world.computer().refused.insert("clear".into(), refused());
    let backups = world.backups();
    backups
        .make(&world.engine(), Actor::ORNIS)
        .expect("a good one is not undone");
    // Also when the backup itself fails.
    world.computer().refused.insert("backup".into(), refused());
    backups.make(&world.engine(), Actor::ORNIS).expect_err("failed");
    assert_eq!(world.stopped(), Vec::<String>::new());
    assert!(read(&world.state, "hold.json").is_none() && read(&world.state, "task.json").is_none());
    assert!(!world.computer().exchange.is_empty());
    world.computer().refused.clear();
    backups.doors.clear_what_stayed();
    assert!(world.computer().exchange.is_empty());
    world.done();
    backups.doors.clear_what_stayed();
    assert_eq!(world.done(), Vec::<String>::new(), "only once");
}

/// A failure after the services run again does not stop them.
#[test]
fn bkp_1_4_case_1c_what_runs_again_is_not_stopped_when_the_writing_fails() {
    let world = every_form("goes-on");
    let refused = json!({ "reason": "system", "code": null });
    world.computer().refused.insert("backup".into(), refused);
    world.backups().make(&world.engine(), Actor::ORNIS).expect_err("failed");
    let done = world.done();
    let resumed = done
        .iter()
        .position(|done| done == "start ornis-ceyx")
        .expect("started");
    assert!(!done[resumed..].iter().any(|done| done.starts_with("stop")), "{done:?}");
    assert_eq!(world.stopped(), Vec::<String>::new());
}

#[test]
fn bkp_1_11_case_1d_the_copy_of_the_record_is_of_one_instant_while_entries_are_written() {
    let world = without_a_pause("record");
    let engine = world.engine();
    let backups = world.backups();
    // Its first entry, before which there is nothing to copy.
    backups.make(&engine, Actor::ORNIS).expect("made");
    let is_over = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            // So many at the most, so that a failure of the other thread ends the test.
            for _ in 0..20_000 {
                if is_over.load(Ordering::SeqCst) {
                    break;
                }
                let entry = NewEntry {
                    actor: Actor::ORNIS,
                    action: Action::Backup,
                    target: Target::new().with_outcome(Outcome::Done),
                    task: ornis_random::TaskIdentifier::draw(&ornis_random::SystemRandomness).expect("drawn"),
                };
                let mut record = engine.record.lock().expect("whole");
                record.append(&world.clock, entry).expect("written");
                drop(record);
                // The disk in memory keeps every version of a file: without a pause there is no end to them.
                std::thread::sleep(Duration::from_micros(200));
            }
        });
        for _ in 0..10 {
            world.clock.advance(Duration::from_secs(1));
            backups.make(&engine, Actor::ORNIS).expect("made");
            let copy = Arc::new(SimulatedDisk::new());
            for name in ["record.jsonl", "record-head.json"] {
                put(&copy, name, &read(&world.own_exchange, name).expect("copied"));
            }
            let (_, found) = Record::open(copy).expect("a record");
            assert_eq!(found.altered, None);
        }
        is_over.store(true, Ordering::SeqCst);
    });
}

#[test]
fn bkp_1_4_each_service_of_a_pause_is_asked_for_until_it_starts_and_then_never_again() {
    let world = every_form("paused");
    let service = |name: &str| ServiceName::try_from(name.to_owned()).expect("a name");
    let stopped = Status {
        phase: Phase::Stopped,
        exit: None,
    };
    for name in ["ornis-ceyx", "ornis-nucifraga"] {
        world.manager.becomes(&service(name), stopped);
    }
    let mut kept = world.kept();
    kept["paused"] = json!(["ceyx", "gone", "nucifraga"]);
    put(&world.state, "backups.json", kept.to_string().as_bytes());
    let doors = world.backups().doors;
    // The service manager does not answer once: that says nothing of what is installed.
    world.power.fault_at(0, SystemFault::Fail);
    doors.start_paused();
    let waits = world.stopped();
    assert_eq!(waits.len(), 1, "{waits:?}");
    let left = waits[0].trim_start_matches("ornis-").to_owned();
    assert_eq!(world.kept()["paused"], json!([left]));
    // A person stops the one that started: it stays so.
    let started = if left == "ceyx" {
        "ornis-nucifraga"
    } else {
        "ornis-ceyx"
    };
    world.manager.stop(&service(started)).expect("stopped");
    doors.start_paused();
    assert_eq!(
        (world.stopped(), &world.kept()["paused"]),
        (vec![started.to_owned()], &json!([]))
    );
}

/// `ornis` while it runs, with the folder `chosen` of its configuration.
struct Running {
    world: World,
    state: State,
    backups: RunningBackups,
    zone: Zone,
}

impl Running {
    /// End it: what is left is the computer.
    fn end(self) -> World {
        self.backups.end();
        drop(self.state);
        self.world
    }

    fn start(world: World, chosen: &str) -> Self {
        let mut state = State::open(Arc::new(world.state.clone()), &world.clock).expect("open");
        let zone = Zone::named("America/Bogota").expect("a zone");
        let hour = HourOfDay::parse("02:30").expect("an hour");
        let chosen = (hour, Some(PathBuf::from(chosen)));
        let backups = RunningBackups::start(world.backups(), world.engine(), chosen, &mut state, &zone);
        let mut running = Self {
            world,
            state,
            backups: backups.expect("started"),
            zone,
        };
        running.follow(running.world.clock.now());
        running
    }

    fn follow(&mut self, now: SystemTime) {
        self.backups.follow(&mut self.state, now, &self.zone);
    }

    fn until(&mut self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        while !is_so(self) {
            assert!(began.elapsed() < Duration::from_secs(30), "{what}: {:?}", self.causes());
            std::thread::sleep(Duration::from_millis(5));
            self.follow(self.world.clock.now());
        }
    }

    fn causes(&self) -> Vec<Cause> {
        let person = Person {
            issuer: "https://identity.example".into(),
            subject: "person-1".into(),
        };
        let administrator = Viewer {
            person,
            roles: [Role::Administrator].into(),
        };
        let seen = self.state.board.seen_by(&administrator);
        seen.iter().map(|notice| notice.cause.clone()).collect()
    }

    fn done_of(&self, what: &str) -> usize {
        self.world.computer().done.iter().filter(|done| *done == what).count()
    }
}

#[test]
fn bkp_1_7_and_bkp_1_8_a_folder_of_the_configuration_that_is_not_there_is_told_and_tried_again() {
    const OTHER: &str = "/mnt/other";
    let absent = Cause::BackupFolderAbsent { folder: OTHER.into() };
    let world = without_a_pause("not-there");
    world.computer().folder = Some(refused());
    let mut ornis = Running::start(world, OTHER);
    ornis.until("it is told", |ornis| ornis.causes() == [absent.clone()]);
    // Meanwhile the backups go on to the earlier one.
    assert!(ornis.backups.make_now(Actor::ORNIS));
    ornis.until("a backup", |ornis| !ornis.world.files().is_empty());
    assert_eq!(ornis.world.kept()["folder"]["path"], CHOSEN);
    // Its disk comes: nobody starts anything again.
    ornis.world.computer().folder = None;
    let room = SimulatedRoom::new(support::PLENTY);
    ornis.world.volumes.connect(OTHER, SimulatedDisk::new(), room);
    ornis.until("the next look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    ornis.until("it is used", |ornis| {
        ornis.world.kept()["folder"]["path"] == OTHER && !ornis.causes().contains(&absent)
    });
    // And back to the first one: what was said of the other goes (BKP-1.8).
    let none = Cause::BackupNoneInFolder { folder: OTHER.into() };
    ornis.until("none there", |ornis| {
        ornis.causes().contains(&none) || ornis.world.kept()["backups"].as_array().map_or(0, Vec::len) > 1
    });
    let Running { world, state, .. } = ornis;
    drop(state);
    let ornis = Running::start(world, CHOSEN);
    assert!(!ornis.causes().contains(&none), "{:?}", ornis.causes());
}

/// Without any earlier folder there is a notice too, and `ornis` starts again to see the new one once a day, at night.
#[test]
fn bkp_1_7_a_first_folder_that_is_not_seen_is_told_and_looked_for_only_in_the_quiet_hour() {
    let world = without_a_pause("first");
    world.volumes.take_out(Path::new(CHOSEN));
    let mut kept = world.kept();
    kept["folder"] = json!(null);
    put(&world.state, "backups.json", kept.to_string().as_bytes());
    let mut ornis = Running::start(world, CHOSEN);
    let absent = Cause::BackupFolderAbsent { folder: CHOSEN.into() };
    ornis.until("it is told", |ornis| ornis.causes() == [absent.clone()]);
    ornis.until("the first start", |ornis| ornis.done_of("start ornis") == 1);
    let night = ornis.world.clock.now() + DAY;
    ornis.follow(night - Duration::from_secs(12 * 3600));
    ornis.follow(night);
    ornis.follow(night + Duration::from_secs(60));
    ornis.until("the second start", |ornis| ornis.done_of("start ornis") == 2);
    ornis.follow(night + Duration::from_secs(12 * 3600));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(ornis.done_of("start ornis"), 2);
}

#[test]
fn bkp_3_1_and_bkp_1_7_without_its_folder_the_test_of_the_week_waits_and_the_folder_is_told() {
    let world = without_a_pause("no-test");
    world.backups().make(&world.engine(), Actor::ORNIS).expect("made");
    let mut ornis = Running::start(world, CHOSEN);
    ornis.until("the first look", |ornis| ornis.done_of("clear") > 0);
    ornis.world.volumes.take_out(Path::new(CHOSEN));
    ornis.world.clock.advance(DAY);
    ornis.follow(ornis.world.clock.now());
    let absent = Cause::BackupFolderAbsent { folder: CHOSEN.into() };
    ornis.until("it is told", |ornis| ornis.causes().contains(&absent));
    assert!(!ornis.causes().contains(&Cause::RestoreTestFailed));
    assert_eq!(ornis.world.kept()["tested"], json!(null));
    let (disk, room) = (ornis.world.disk.clone(), ornis.world.room.clone());
    ornis.world.volumes.connect(CHOSEN, disk, room);
    ornis.until("the test", |ornis| ornis.world.kept()["tested"]["outcome"] == "good");
}

#[test]
fn prc_4_1_a_backup_that_pauses_does_not_begin_by_day_after_it_waited() {
    let world = World::new("late", vec![sheet("ceyx", json!({ "method": "stopped_copy" }))]);
    let mut ornis = Running::start(world, CHOSEN);
    let night = ornis.world.clock.now() + DAY;
    // It is due at night, and the computer slept until noon before its thread began.
    ornis.world.clock.advance(DAY + Duration::from_secs(10 * 3600));
    ornis.follow(night);
    let next = night + DAY;
    ornis.until("it is told", |ornis| ornis.causes() == [Cause::BackupMissed { next }]);
    assert_eq!((ornis.done_of("stop ornis-ceyx"), ornis.world.files()), (0, vec![]));
    // One that a person asks for has no hour.
    assert!(ornis.backups.make_now(Actor::ORNIS));
    ornis.until("a backup", |ornis| !ornis.world.files().is_empty());
}

#[test]
fn prc_4_2_the_missed_days_count_once_while_something_else_runs() {
    let world = World::new("busy", vec![sheet("ceyx", json!({ "method": "stopped_copy" }))]);
    let mut ornis = Running::start(world, CHOSEN);
    let name = FileName::new("lock").expect("a name");
    let state = ornis.world.state.clone();
    let lock = state.lock(&name).expect("asked").expect("free");
    // A backup of a person waits for the task that has the lock.
    assert!(ornis.backups.make_now(Actor::ORNIS));
    let night = ornis.world.clock.now() + 3 * DAY;
    for minute in 0..5 {
        ornis.follow(night + Duration::from_secs(60 * minute));
    }
    let missed = |ornis: &Running| {
        ornis
            .causes()
            .iter()
            .any(|cause| matches!(cause, Cause::BackupMissed { .. }))
    };
    assert!(!missed(&ornis), "told when it runs or waits");
    drop(lock);
}

/// What the updater answers for the folder of a disk that is not there.
fn refused() -> Value {
    json!({ "outcome": "refused", "reason": "folder-refused", "code": "ORN_PRC_FOLDER_REFUSED" })
}

/// The unit of Linux hides the folders of persons: one in use that lost its permission is not there at all.
#[test]
fn bkp_1_8_a_hidden_folder_in_use_that_lost_its_permission_gets_it_again_once_and_ornis_starts() {
    const HOME: &str = "/home/ana/disk";
    let world = without_a_pause("hidden");
    world.choose(HOME, "00112233445566778899aabbccddeeff");
    world.volumes.take_out(Path::new(CHOSEN));
    let allowed = format!("allow again {HOME:?}");
    let mut ornis = Running::start(world, HOME);
    ornis.until("the start", |ornis| ornis.done_of("start ornis") == 1);
    assert_eq!(ornis.done_of(&allowed), 1);
    ornis.until("a look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    ornis.until("another look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    assert_eq!((ornis.done_of("start ornis"), ornis.done_of(&allowed)), (1, 1));
    // The start did not help: nothing is tried again at the next ones, whatever the day.
    let mut world = ornis.end();
    for _ in 0..2 {
        world.clock.advance(DAY);
        world.computer().done.clear();
        let mut ornis = Running::start(world, HOME);
        ornis.until("a look", |ornis| ornis.backups.make_now(Actor::ORNIS));
        ornis.until("another look", |ornis| ornis.backups.make_now(Actor::ORNIS));
        assert_eq!(ornis.done_of(&allowed), 0);
        world = ornis.end();
    }
}

/// In the place of a disk that is out the updater finds no folder that was used, and nothing starts again by day.
#[test]
fn bkp_1_7_the_empty_place_of_a_disk_that_is_out_is_never_given() {
    const HOME: &str = "/home/ana/disk";
    let world = without_a_pause("empty-place");
    world.choose(HOME, "00112233445566778899aabbccddeeff");
    world.volumes.take_out(Path::new(CHOSEN));
    world.computer().folder = Some(refused());
    world.clock.advance(Duration::from_secs(10 * 3600));
    let mut ornis = Running::start(world, HOME);
    ornis.until("a look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    ornis.until("another look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    assert_eq!(
        ornis.done_of(&format!("allow {HOME:?}")),
        0,
        "only what was used, and never made"
    );
    assert_eq!(ornis.done_of("start ornis"), 0);
}

/// A backup that pauses nobody runs late, by day: the start that would show its folder waits for the quiet hour.
#[test]
fn bkp_1_7_case_6m_ornis_starts_again_at_the_quiet_hour_and_never_by_day() {
    const HOME: &str = "/home/ana/disk";
    let world = without_a_pause("by-day");
    world.choose(HOME, "00112233445566778899aabbccddeeff");
    world.volumes.take_out(Path::new(CHOSEN));
    world.computer().folder = Some(refused());
    let mut ornis = Running::start(world, HOME);
    // The computer was off at night: the first look is at midday.
    ornis.world.clock.advance(DAY + Duration::from_secs(10 * 3600));
    ornis.follow(ornis.world.clock.now());
    let absent = Cause::BackupFolderAbsent { folder: HOME.into() };
    ornis.until("it is told", |ornis| ornis.causes() == [absent.clone()]);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(ornis.done_of("start ornis"), 0);
    ornis.world.clock.advance(Duration::from_secs(14 * 3600));
    ornis.until("the start", |ornis| ornis.done_of("start ornis") == 1);
}

/// A cut may leave the permission with a folder that was not used in the end.
#[test]
fn bkp_1_8_the_folder_in_use_is_allowed_again_at_a_start_and_only_once() {
    let world = without_a_pause("again");
    let allowed = format!("allow again {CHOSEN:?}");
    let mut ornis = Running::start(world, CHOSEN);
    assert_eq!(ornis.done_of(&allowed), 0, "it can be written");
    ornis.until("a backup", |ornis| ornis.backups.make_now(Actor::ORNIS));
    ornis.until("it is made", |ornis| ornis.world.files().len() == 1);
    let world = ornis.end();
    world.disk.fault_at(0, Fault::RefuseAfter(0));
    let mut ornis = Running::start(world, CHOSEN);
    assert_eq!(ornis.done_of(&allowed), 1);
    ornis.until("a look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    ornis.until("it ends", |ornis| {
        ornis.world.kept()["backups"]
            .as_array()
            .is_some_and(|all| all.len() == 2)
    });
    ornis.until("another look", |ornis| ornis.backups.make_now(Actor::ORNIS));
    assert_eq!(ornis.done_of(&allowed), 1, "no backup asks for it");
}

/// Each refusal of the updater leaves a line in its log: it is asked less and less.
#[test]
fn bkp_1_7_a_folder_that_the_updater_refuses_is_asked_for_after_longer_and_longer_waits() {
    let world = without_a_pause("refused");
    world.computer().folder = Some(refused());
    let mut ornis = Running::start(world, "/mnt/other");
    // A look comes after each backup that a person asks for, here every minute.
    for _ in 0..120 {
        ornis.world.clock.advance(Duration::from_secs(60));
        let looks = ornis.done_of("measure");
        ornis.until("the thread is free", |ornis| ornis.backups.make_now(Actor::ORNIS));
        ornis.until("a look", |ornis| ornis.done_of("measure") > looks);
    }
    let asked = ornis.done_of("allow \"/mnt/other\"");
    assert!((5..=8).contains(&asked), "{asked} times in two hours");
}

/// The start waits while a task runs, and that night does not count.
#[test]
fn bkp_1_7_ornis_does_not_start_again_while_a_task_runs() {
    let world = without_a_pause("task-runs");
    world.choose("/home/ana/disk", "00112233445566778899aabbccddeeff");
    world.volumes.take_out(Path::new(CHOSEN));
    world.computer().folder = Some(refused());
    let mut ornis = Running::start(world, "/home/ana/disk");
    let state = ornis.world.state.clone();
    let lock = state.lock(&FileName::new("lock").expect("a name"));
    let night = ornis.world.clock.now() + DAY;
    ornis.follow(night);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(ornis.done_of("start ornis"), 0);
    drop(lock);
}

/// Case 15b of `processes.md`: a new folder without room, and one that the person looked at and did not take.
#[test]
fn bkp_1_8_case_15b_a_new_folder_without_room_or_cancelled_leaves_the_earlier_backups() {
    let world = without_a_pause("no-room-there");
    world.backups().make(&world.engine(), Actor::ORNIS).expect("made");
    let earlier = (world.files(), world.kept());
    assert_eq!(world.backups().doors.allow(Path::new("/mnt/other")), Ok(None));
    assert_eq!((world.files(), world.kept()), earlier, "cancelled");
    let little = Room { free: 10, total: 1000 };
    world
        .volumes
        .connect("/mnt/other", SimulatedDisk::new(), SimulatedRoom::new(little));
    let mut ornis = Running::start(world, "/mnt/other");
    assert!(ornis.backups.make_now(Actor::ORNIS));
    ornis.until("it failed", |ornis| ornis.causes().contains(&Cause::BackupFailed));
    assert_eq!(ornis.world.files(), earlier.0);
    assert_eq!(ornis.world.kept()["backups"][1]["code"], "ORN_BKP_SPACE");
}
