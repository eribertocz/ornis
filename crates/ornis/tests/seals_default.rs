//! The recommended outside copy in a configuration that names no service (BKP-4.2, case 16c): one of the two companies answers, and the
//! instant of that copy is there also after `ornis` starts again.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-seals/tests/support/authority.rs"]
mod authority;
#[path = "support/restores.rs"]
mod support;

use authority::{Authority, Wish};
use ornis::seals::{Chosen, Copies, Kind, RunningSeals, SealDoors, SimulatedSealFolders, StampsFile};
use ornis::state::State;
use ornis_access::ConfirmedAction;
use ornis_clock::{Clock, HourOfDay, ManualClock, Zone};
use ornis_configuration::{Configuration, OutsideCopy};
use ornis_durable::SimulatedDisk;
use ornis_random::SystemRandomness;
use ornis_record::{Action, Actor, NewEntry, Target};
use ornis_seals::{NoAnswer, SimulatedTimeStamping};
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::{World, rotations};

const RIGHT: &str = "http://timestamp.digicert.com";
const SILENT: &str = "http://timestamp.sectigo.com";

/// The copies of `kind`, followed by a program that starts now.
fn start(clock: &ManualClock, doors: SealDoors, kind: &Kind) -> RunningSeals {
    let kind = kind.clone();
    let hour = HourOfDay::parse("02:30").expect("an hour");
    RunningSeals::new(
        Some(OutsideCopy::Timestamp),
        Some(Copies { doors, kind }),
        hour,
        Arc::new(clock.clone()),
    )
}

#[test]
fn bkp_4_2_and_bkp_4_7_case_16c_one_company_that_answers_is_enough_and_its_instant_outlives_the_start() {
    // Only for who confirms the choice and for the updater, which has nothing to do here.
    let confirming = World::new("seals-default").start();
    let (disk, clock) = (SimulatedDisk::new(), ManualClock::at(authority::now()));
    let authority = Arc::new(Authority::new());
    let (signs, now) = (authority.clone(), clock.clone());
    let services = SimulatedTimeStamping::new(move |address, question| match address {
        RIGHT => Ok(signs.answer(question, &Wish::at(now.now()))),
        _ => Err(NoAnswer::Silent),
    });
    let open = || State::open(Arc::new(disk.clone()), &clock).expect("open");
    let doors = |state: &State| SealDoors {
        stamping: Arc::new(services.clone()),
        roots: Arc::new(vec![authority.root()]),
        folders: Arc::new(SimulatedSealFolders::default()),
        stamps: StampsFile::new(state.disk.clone()),
        state: state.disk.clone(),
        record: state.record.clone(),
        randomness: Arc::new(SystemRandomness),
        updater: confirming.backups.doors.office.updater.clone(),
    };
    let mut state = open();
    let entry = NewEntry {
        actor: Actor::ORNIS,
        action: Action::Backup,
        target: Target::new(),
        task: ornis_random::TaskIdentifier::draw(&SystemRandomness).expect("random"),
    };
    state
        .record
        .lock()
        .expect("no panic")
        .append(&clock, entry)
        .expect("written");
    let configuration = Configuration::parse(b"installation.name = \"tejidos\"\n").expect("valid");
    let kind = Kind::Stamps(configuration.seals.timestamp_services);
    let authorized = rotations::authorized(ConfirmedAction::ChangeOutsideCopy);
    let turned_on = doors(&state).choose(authorized, Chosen::Copy(kind.clone()), &clock);
    assert_eq!(turned_on.expect("one is enough").silent, [SILENT]);
    assert_eq!(services.asked(), [RIGHT, SILENT]);
    // The program keeps its instant, and the next one says the same.
    let zone = Zone::named("America/Bogota").expect("a zone");
    let mut running = start(&clock, doors(&state), &kind);
    running.in_use().set(
        Some(Copies {
            doors: doors(&state),
            kind: kind.clone(),
        }),
        Some(clock.now()),
    );
    let (kept, end) = (clock.now(), Instant::now() + Duration::from_secs(20));
    while state.memory.keep(state.disk.as_ref()).is_err() || running.in_use().last().is_none() {
        assert!(Instant::now() < end, "never kept");
        running.follow(&mut state, clock.now(), &zone);
    }
    running.follow(&mut state, clock.now(), &zone);
    drop((running, state));
    clock.advance(Duration::from_secs(60));
    let mut state = open();
    let mut running = start(&clock, doors(&state), &kind);
    running.follow(&mut state, clock.now(), &zone);
    let last = running.in_use().last().expect("that of before");
    assert!(last <= kept && kept.duration_since(last).expect("before") < Duration::from_secs(1));
}
