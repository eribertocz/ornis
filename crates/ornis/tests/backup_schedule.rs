//! When the backups and their tests run while `ornis` does (BKP-1.1, BKP-1.2, BKP-3, PRC-4), what the notices say, and the
//! suite of the folder of a person (ARC-2.2).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/backups.rs"]
mod support;

use ornis::backup::{OWN_FOLDER, RunningBackups, SimulatedVolumes, SystemVolumes, Volumes};
use ornis::state::State;
use ornis_clock::{Clock, HourOfDay, Zone};
use ornis_durable::{Disk, DiskError, FileName, SimulatedDisk, SimulatedRoom};
use ornis_notices::{Cause, Person, Role, Viewer};
use ornis_record::Actor;
use ornis_schedule::LATEST_START;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::{CHOSEN, DAY, World, commands, sheet};

/// `ornis` while it runs.
struct Running {
    world: World,
    state: State,
    backups: RunningBackups,
    zone: Zone,
}

impl Running {
    fn start(world: World, chosen: &str) -> Self {
        let mut state = State::open(Arc::new(world.state.clone()), &world.clock).expect("open");
        let zone = Zone::named("America/Bogota").expect("a zone");
        let chosen = (HourOfDay::parse("02:30").expect("an hour"), Some(PathBuf::from(chosen)));
        let backups = RunningBackups::start(world.backups(), world.engine(), chosen, &mut state, &zone);
        let mut running = Self {
            world,
            state,
            backups: backups.expect("started"),
            zone,
        };
        running.follow();
        running
    }

    fn follow(&mut self) {
        self.backups.follow(&mut self.state, self.world.clock.now(), &self.zone);
    }

    /// Follow it until `is_so`.
    fn until(&mut self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        while !is_so(self) {
            assert!(began.elapsed() < Duration::from_secs(30), "{what}: {:?}", self.causes());
            std::thread::sleep(Duration::from_millis(5));
            self.follow();
        }
    }

    fn causes(&self) -> Vec<Cause> {
        let administrator = Viewer {
            person: Person {
                issuer: "https://identity.example".into(),
                subject: "person-1".into(),
            },
            roles: [Role::Administrator].into(),
        };
        let seen = self.state.board.seen_by(&administrator);
        seen.iter().map(|notice| notice.cause.clone()).collect()
    }

    /// How often it started again.
    fn starts(&self) -> usize {
        let computer = self.world.computer();
        computer.done.iter().filter(|done| *done == "start ornis").count()
    }

    fn count(&self) -> usize {
        self.world.kept()["backups"].as_array().map_or(0, Vec::len)
    }
}

fn pausing(test: &str) -> World {
    World::new(test, vec![sheet("ceyx", json!({ "method": "stopped_copy" }))])
}

#[test]
fn bkp_1_1_and_bkp_3_1_a_backup_at_each_quiet_hour_and_its_test_every_week() {
    let mut ornis = Running::start(pausing("nightly"), CHOSEN);
    assert_eq!(ornis.count(), 0, "known since now");
    ornis.world.clock.advance(DAY);
    ornis.follow();
    ornis.until("the backup", |ornis| ornis.count() == 1);
    // Not twice on one night, and the test only once.
    ornis.until("the test", |ornis| ornis.world.kept()["tested"] != json!(null));
    ornis.follow();
    assert_eq!(ornis.count(), 1);
    for night in 2..=8 {
        ornis.world.clock.advance(DAY);
        ornis.follow();
        ornis.until("the next one", |ornis| ornis.count() == night);
    }
    ornis.until("the second test", |ornis| {
        ornis.world.kept()["tested"]["instant"] == "2027-01-03T07:30:00Z"
    });
    // After the first test that ended well, a person is asked to try the recovery key (BKP-3.2).
    ornis.world.clock.advance(Duration::from_secs(1));
    assert!(ornis.backups.make_now(Actor::ORNIS));
    ornis.until("the offer", |ornis| ornis.causes() == [Cause::RecoveryKeyTest]);
}

#[test]
fn bkp_1_2_back_up_now_makes_one_at_once_and_only_one_at_a_time() {
    let mut ornis = Running::start(pausing("now"), CHOSEN);
    assert!(ornis.backups.make_now(Actor::ORNIS));
    ornis.until("the backup", |ornis| {
        ornis.count() == 1 && ornis.world.computer().done.len() > 5
    });
    ornis.until("the next one", |ornis| {
        ornis.world.clock.advance(Duration::from_secs(1));
        ornis.backups.make_now(Actor::ORNIS)
    });
    // The last one of a day takes the place of the one before (BKP-1.1).
    ornis.until("the second", |ornis| {
        ornis.count() == 1 && ornis.world.kept()["backups"][0]["instant"] != "2026-12-26T07:30:00Z"
    });
}

/// Case 15f: a cut came between the good backup of a new recovery key and the deletion of the earlier ones.
#[test]
fn bkp_2_5_case_15f_the_backups_of_an_earlier_recovery_key_are_deleted_at_the_next_look() {
    let world = pausing("earlier-key");
    let backups = world.backups();
    for _ in 0..2 {
        backups.make(&world.engine(), Actor::ORNIS).expect("a backup");
        world.clock.advance(DAY);
    }
    let of_another = |kept: &mut ornis::backup::KeptBackups| kept.backups[0].recovery = Some("e".repeat(64));
    backups.doors.kept.change(of_another).expect("kept");
    let last = backups.doors.kept.now().backups[1].instant;
    let mut ornis = Running::start(world, CHOSEN);
    ornis.until("the deletion", |ornis| ornis.count() == 1);
    let left = ornis.backups.backups.doors.kept.now().backups;
    assert_eq!(left[0].instant, last);
}

/// Asleep for three nights: a backup that pauses waits for the next quiet hour, and one notice counts them (PRC-4.2).
#[test]
fn prc_4_2_and_ntc_1_5_a_backup_that_pauses_and_was_missed_is_told_once_with_its_days() {
    let mut ornis = Running::start(pausing("missed"), CHOSEN);
    ornis.world.clock.advance(3 * DAY + Duration::from_secs(3 * 3600));
    ornis.follow();
    ornis.follow();
    assert!(
        matches!(ornis.causes()[..], [Cause::BackupMissed { .. }]),
        "{:?}",
        ornis.causes()
    );
    assert_eq!(ornis.count(), 0);
    ornis.world.clock.advance(Duration::from_secs(21 * 3600));
    ornis.follow();
    ornis.until("the backup", |ornis| ornis.count() == 1);
    ornis.until("no notice", |ornis| {
        !ornis
            .causes()
            .iter()
            .any(|cause| matches!(cause, Cause::BackupMissed { .. }))
    });
    // One that pauses nobody runs as soon as it can.
    let world = World::new("late", vec![sheet("ceyx", commands("both"))]);
    let mut ornis = Running::start(world, CHOSEN);
    ornis.world.clock.advance(DAY + Duration::from_secs(9 * 3600));
    ornis.follow();
    ornis.until("the late one", |ornis| ornis.count() == 1);
}

#[test]
fn ntc_1_5_and_bkp_1_6_case_1_three_nights_that_fail_are_one_notice_until_the_next_good_one() {
    let mut ornis = Running::start(pausing("fails"), CHOSEN);
    ornis.world.computer().failing.insert("ornis-ceyx-verify-backup".into());
    for night in 1..=3 {
        ornis.world.clock.advance(DAY);
        ornis.follow();
        ornis.until("a failed one", |ornis| {
            ornis.count() == night && ornis.causes() == [Cause::BackupFailed]
        });
    }
    ornis.world.computer().failing.clear();
    ornis.world.clock.advance(DAY);
    ornis.follow();
    ornis.until("a good one", |ornis| {
        ornis.count() == 1 && !ornis.causes().contains(&Cause::BackupFailed)
    });
}

/// The unit of Linux sees a disk that comes later, as `disk_comes_back.rs` proves, but not in a folder that it hides: there
/// `ornis` starts again by itself, at most once a day.
#[test]
fn bkp_1_7_case_6m_a_disk_that_was_not_there_at_the_start_is_used_when_it_comes() {
    for (folder, expected) in [(CHOSEN, 0), ("/home/ana/disk", 1)] {
        let world = pausing("absent");
        world.choose(folder, "00112233445566778899aabbccddeeff");
        world.volumes.take_out(Path::new(CHOSEN));
        let refused = json!({ "outcome": "refused", "reason": "folder-refused", "code": "ORN_PRC_FOLDER_REFUSED" });
        world.computer().folder = Some(refused);
        let mut ornis = Running::start(world, folder);
        ornis.world.clock.advance(DAY);
        ornis.follow();
        let absent = Cause::BackupFolderAbsent { folder: folder.into() };
        ornis.until("the start", |ornis| ornis.starts() == expected);
        if expected == 1 {
            // A real one ends there: this one goes on in the same night.
            ornis.follow();
        }
        ornis.until("the notice", |ornis| ornis.causes() == [absent.clone()]);
        let (disk, room) = (ornis.world.disk.clone(), ornis.world.room.clone());
        ornis.world.volumes.connect(folder, disk, room);
        ornis.world.clock.advance(DAY);
        ornis.follow();
        ornis.until("the notice goes", |ornis| !ornis.causes().contains(&absent));
        assert_eq!(ornis.starts(), expected);
    }
}

#[test]
fn bkp_1_8_and_bkp_1_10_the_folder_of_the_configuration_is_marked_and_used() {
    let world = World::new("configured", vec![sheet("ceyx", commands("both"))]);
    world.backups().make(&world.engine(), Actor::ORNIS).expect("made");
    let other = SimulatedDisk::new();
    let room = SimulatedRoom::new(support::PLENTY);
    world.volumes.connect("/mnt/other", other.clone(), room);
    let mut ornis = Running::start(world, "/mnt/other");
    let marker: serde_json::Value =
        serde_json::from_slice(&support::read(&other, "ornis-folder.json").expect("marked")).expect("JSON");
    let kept = ornis.world.kept();
    assert_eq!(
        kept["folder"],
        json!({ "path": "/mnt/other", "identifier": marker["identifier"] })
    );
    assert_eq!(
        kept["backups"].as_array().map(Vec::len),
        Some(1),
        "the earlier one stays"
    );
    let none = Cause::BackupNoneInFolder {
        folder: "/mnt/other".into(),
    };
    ornis.until("the notice", |ornis| ornis.causes().contains(&none));
    assert!(ornis.backups.make_now(Actor::ORNIS));
    ornis.until("a backup there", |ornis| {
        ornis.count() == 2 && !ornis.causes().contains(&none)
    });
}

/// The suite of the folder of a person, for one that `connect` puts in `chosen`.
fn conforms(volumes: &dyn Volumes, chosen: &Path, connect: impl Fn()) {
    let name = |name: &str| FileName::new(name).expect("a name");
    assert_eq!(volumes.folder(chosen).err(), Some(DiskError::Missing));
    assert!(volumes.room(chosen).is_err());
    assert!(volumes.create(chosen, &name("a")).is_err(), "never made here");
    connect();
    let disk = volumes.folder(chosen).expect("there");
    assert!(volumes.room(chosen).is_ok_and(|room| room.free > 0));
    for content in [&b"a long content"[..], b"short"] {
        let mut file = volumes.create(chosen, &name("a")).expect("made");
        file.write_all(content).expect("written");
        file.finish().expect("whole");
        assert_eq!(disk.read(&name("a")), Ok(Some(content.to_vec())));
    }
}

#[test]
fn arc_2_2_case_4_every_folder_of_a_person_passes_the_same_suite() {
    let simulated = SimulatedVolumes::default();
    conforms(&simulated, Path::new(CHOSEN), || {
        simulated.connect(CHOSEN, SimulatedDisk::new(), SimulatedRoom::new(support::PLENTY));
    });
    let chosen = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("volumes");
    let _absent = std::fs::remove_dir_all(&chosen);
    std::fs::create_dir_all(&chosen).expect("made");
    let folder = chosen.join(OWN_FOLDER);
    conforms(&SystemVolumes, &chosen, || std::fs::create_dir(&folder).expect("made"));
    // What has the name of a new file is never written through.
    std::fs::write(chosen.join("victim"), "whole").expect("written");
    std::fs::remove_file(folder.join("a")).expect("removed");
    std::fs::hard_link(chosen.join("victim"), folder.join("a")).expect("a second name");
    let name = FileName::new("a").expect("a name");
    let file = SystemVolumes.create(&chosen, &name).expect("made");
    file.finish().expect("whole");
    assert_eq!(std::fs::read(chosen.join("victim")).expect("there"), b"whole");
}

/// A person starts a service again at the quiet hour: the backup of the night waits for it, however long it takes.
#[test]
fn adm_7_1_the_backup_of_the_night_waits_for_a_lock_without_a_journal() {
    let mut ornis = Running::start(pausing("held"), CHOSEN);
    let name = FileName::new(ornis_task::LOCK_FILE).expect("a name");
    let held = ornis.world.state.lock(&name).expect("no failure").expect("free");
    ornis.world.clock.advance(DAY);
    ornis.follow();
    // More than the two seconds for which a task looks for a name.
    std::thread::sleep(Duration::from_secs(4));
    ornis.follow();
    assert_eq!((ornis.count(), ornis.causes()), (0, vec![]));
    drop(held);
    ornis.until("the backup", |ornis| ornis.count() == 1);
    assert!(!ornis.causes().contains(&Cause::BackupFailed), "{:?}", ornis.causes());
}

/// One that pauses does not wait into the day: the night is missed, and told with its next one.
#[test]
fn prc_4_2_the_wait_of_the_backup_of_the_night_ends_before_the_day() {
    let mut ornis = Running::start(pausing("held-until-day"), CHOSEN);
    let name = FileName::new(ornis_task::LOCK_FILE).expect("a name");
    let held = ornis.world.state.lock(&name).expect("no failure").expect("free");
    ornis.world.clock.advance(DAY);
    ornis.follow();
    std::thread::sleep(Duration::from_secs(1));
    ornis.world.clock.advance(LATEST_START + Duration::from_secs(1));
    let is_missed = |cause: &Cause| matches!(cause, Cause::BackupMissed { .. });
    ornis.until("it is missed", |ornis| ornis.causes().iter().any(is_missed));
    drop(held);
    ornis.follow();
    assert_eq!(ornis.count(), 0);
}

/// Whoever stops `ornis` does not wait for who holds the lock.
#[test]
fn prc_7_5_a_stop_ends_the_wait_of_the_backup_of_the_night() {
    let mut ornis = Running::start(pausing("held-stop"), CHOSEN);
    let name = FileName::new(ornis_task::LOCK_FILE).expect("a name");
    let held = ornis.world.state.lock(&name).expect("no failure").expect("free");
    ornis.world.clock.advance(DAY);
    ornis.follow();
    std::thread::sleep(Duration::from_millis(500));
    let (done, ended) = std::sync::mpsc::channel();
    let backups = ornis.backups;
    std::thread::spawn(move || {
        backups.end();
        let _heard = done.send(());
    });
    assert!(
        ended.recv_timeout(Duration::from_secs(10)).is_ok(),
        "it waits for the lock"
    );
    drop(held);
    assert_eq!(ornis.world.kept()["backups"].as_array().map_or(0, Vec::len), 0);
}
