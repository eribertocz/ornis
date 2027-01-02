//! The outside copy of the record (BKP-4.2 to BKP-4.4, BKP-4.7), with a service of its own for each test.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-seals/tests/support/authority.rs"]
mod authority;
#[path = "support/people.rs"]
mod people;
#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;

use authority::{Authority, Wish};
use ornis::backup::NotAllowed;
use ornis::identity::Authorized;
use ornis::seals::{
    Chosen, Copies, Kind, NotCopied, NotTurnedOn, RunningSeals, STAMPS_FILE, SealDoors, SimulatedSealFolders,
    StampsFile, TurnedOn,
};
use ornis::state::State;
use ornis_access::{ConfirmedAction, FreshSignIn};
use ornis_catalog::ErrorKey;
use ornis_clock::{Clock, HourOfDay, ManualClock, Zone};
use ornis_configuration::{OutsideCopy, StampAddress};
use ornis_durable::{Disk, DiskError, FileName, SimulatedDisk};
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_notices::{Cause, Person, Role, Viewer};
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, HEAD_FILE, NewEntry, Outcome, RECORD_FILE, Target, TargetMember};
use ornis_seals::{NoAnswer, SimulatedTimeStamping};
use serde_json::{Value, json};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const ONE: &str = "https://stamp.example.com/tsa";
const OTHER: &str = "http://stamp.example.org";
const HOUR: Duration = Duration::from_secs(60 * 60);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// What each service does now.
type Doing = Arc<Mutex<[Service; 2]>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Service {
    Right,
    Silent,
    OtherNonce,
    OtherDigest,
}

/// The updater, which makes folders or refuses them.
struct Updater(Arc<Mutex<Vec<Value>>>, bool);

impl Caller for Updater {
    fn call(&self, message: &[u8]) -> Result<Vec<u8>, CallError> {
        let message: Value = serde_json::from_slice(message).expect("JSON");
        self.0.lock().expect("no panic").push(message);
        let (outcome, reason, code) = if self.1 {
            ("done", None, None)
        } else {
            ("refused", Some("folder-no-owners"), Some("ORN_PRC_FOLDER_REFUSED"))
        };
        let answer = json!({ "version": 1, "outcome": outcome, "reason": reason, "code": code, "address": null, "certificate": null, "refused_by_others": null });
        Ok(answer.to_string().into_bytes())
    }

    fn call_with(&self, message: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        self.call(message)
    }
}

/// An installation.
struct World {
    disk: SimulatedDisk,
    clock: ManualClock,
    authority: Arc<Authority>,
    doing: Doing,
    services: SimulatedTimeStamping,
    folders: SimulatedSealFolders,
    asked: Arc<Mutex<Vec<Value>>>,
    allows: bool,
}

fn services() -> [StampAddress; 2] {
    [ONE, OTHER].map(|address| StampAddress::parse(address).expect("an address"))
}

fn authorized() -> Authorized {
    let (world, running) = people::World::with(&["ana"], &[]);
    let now = world.clock.now();
    let sign_in = FreshSignIn {
        issuer: people::ISSUER.to_owned(),
        subject: "ana".to_owned(),
        instant: Some(now),
        methods: Some(vec!["phr".to_owned()]),
    };
    let action = ConfirmedAction::ChangeOutsideCopy;
    let confirmed = running
        .people
        .confirm((action, None), &people::subject("ana"), &sign_in, now);
    let confirmed = confirmed.expect("confirmed");
    running.people.authorize(&confirmed, action).expect("authorized")
}

impl World {
    fn new() -> Self {
        let clock = ManualClock::at(authority::now());
        let authority = Arc::new(Authority::new());
        let doing: Doing = Arc::new(Mutex::new([Service::Right; 2]));
        let (signs, does, now) = (authority.clone(), doing.clone(), clock.clone());
        let services = SimulatedTimeStamping::new(move |address, question| {
            let does = does.lock().unwrap_or_else(PoisonError::into_inner);
            let mut wish = Wish::at(now.now());
            match does[usize::from(address == OTHER)] {
                Service::Silent => return Err(NoAnswer::Silent),
                Service::OtherNonce => wish.nonce = Some(None),
                Service::OtherDigest => wish.digest = Some([9; 32]),
                Service::Right => {}
            }
            Ok(signs.answer(question, &wish))
        });
        Self {
            disk: SimulatedDisk::new(),
            clock,
            authority,
            doing,
            services,
            folders: SimulatedSealFolders::default(),
            asked: Arc::default(),
            allows: true,
        }
    }

    fn does(&self, one: Service, other: Service) {
        *self.doing.lock().expect("no panic") = [one, other];
    }

    fn state(&self) -> State {
        State::open(Arc::new(self.disk.clone()), &self.clock).expect("open")
    }

    fn doors(&self, state: &State) -> SealDoors {
        SealDoors {
            stamping: Arc::new(self.services.clone()),
            roots: Arc::new(vec![self.authority.root()]),
            folders: Arc::new(self.folders.clone()),
            stamps: StampsFile::new(state.disk.clone()),
            state: state.disk.clone(),
            record: state.record.clone(),
            randomness: Arc::new(SystemRandomness),
            updater: Arc::new(Updater(self.asked.clone(), self.allows)),
        }
    }

    fn write(&self, state: &State, action: Action, outcome: Outcome) {
        let entry = NewEntry {
            actor: Actor::ORNIS,
            action,
            target: Target::new().with_outcome(outcome),
            task: TaskIdentifier::draw(&SystemRandomness).expect("randomness"),
        };
        let mut record = state.record.lock().expect("no panic");
        record.append(&self.clock, entry).expect("written");
    }

    fn lines(&self) -> Vec<Value> {
        let name = FileName::new(STAMPS_FILE).expect("a name");
        let content = self.disk.read(&name).expect("readable").unwrap_or_default();
        let lines = content.split(|byte| *byte == b'\n').filter(|line| !line.is_empty());
        lines.map(|line| serde_json::from_slice(line).expect("JSON")).collect()
    }

    fn choose(&self, state: &State, chosen: Chosen) -> Result<TurnedOn, NotTurnedOn> {
        self.doors(state).choose(authorized(), chosen, &self.clock)
    }
}

fn recorded(state: &State) -> Vec<(Action, Option<String>)> {
    let entries = state.record.lock().expect("no panic").read(1, 100).expect("read");
    let of = |entry: &ornis_record::Entry| {
        let item = entry.target.known.get(TargetMember::Item).map(str::to_owned);
        (entry.action.known().expect("known"), item)
    };
    entries.iter().map(of).collect()
}

fn setting(action: Action) -> (Action, Option<String>) {
    (action, Some("seals.outside_copy".to_owned()))
}

fn causes(state: &State) -> Vec<Cause> {
    let viewer = Viewer {
        person: Person {
            issuer: people::ISSUER.into(),
            subject: "ana".into(),
        },
        roles: [Role::Administrator].into(),
    };
    let seen = state.board.seen_by(&viewer);
    seen.iter().map(|notice| notice.cause.clone()).collect()
}

/// The outside copy while `ornis` runs.
struct Following<'world> {
    world: &'world World,
    state: State,
    seals: RunningSeals,
    zone: Zone,
}

impl<'world> Following<'world> {
    fn start(world: &'world World, chosen: Option<OutsideCopy>, kind: Option<Kind>) -> Self {
        let state = world.state();
        let doors = world.doors(&state);
        let copies = kind.map(|kind| Copies { doors, kind });
        let hour = HourOfDay::parse("02:30").expect("an hour");
        Self {
            seals: RunningSeals::new(chosen, copies, hour, Arc::new(world.clock.clone())),
            world,
            state,
            zone: Zone::named("America/Bogota").expect("a zone"),
        }
    }

    fn stamps(world: &'world World) -> Self {
        Self::start(world, Some(OutsideCopy::Timestamp), Some(Kind::Stamps(services())))
    }

    fn follow(&mut self) {
        self.seals.follow(&mut self.state, self.world.clock.now(), &self.zone);
    }

    /// Follow it until `is_so`.
    fn until(&mut self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        self.follow();
        while !is_so(self) {
            assert!(
                began.elapsed() < Duration::from_secs(20),
                "{what}: {:?}",
                causes(&self.state)
            );
            std::thread::sleep(Duration::from_millis(5));
            self.follow();
        }
    }

    /// The addresses that are asked by the looks of a moment.
    fn asked_now(&mut self) -> usize {
        self.world.services.asked();
        for _ in 0..10 {
            self.follow();
            std::thread::sleep(Duration::from_millis(5));
        }
        self.world.services.asked().len()
    }
}

#[test]
fn bkp_4_2_and_bkp_4_3_two_services_stamp_the_head_of_the_record_and_each_line_can_be_checked() {
    let world = World::new();
    let state = world.state();
    world.write(&state, Action::Backup, Outcome::Done);
    let turned_on = world.choose(&state, Chosen::Copy(Kind::Stamps(services())));
    assert_eq!(turned_on, Ok(TurnedOn::default()));
    let lines = world.lines();
    let of_line = include_str!("../contract/stamps-1.schema.json");
    let of_line: Value = serde_json::from_str(of_line).expect("JSON");
    let example: Value = serde_json::from_str(include_str!("../contract/examples/stamps-1.jsonl")).expect("JSON");
    assert!(schema::is_valid(&of_line, &example));
    let services: Vec<&Value> = lines.iter().map(|line| &line["service"]).collect();
    assert_eq!(services, [ONE, OTHER]);
    let head = lines[0]["head"].clone();
    for line in &lines {
        assert!(schema::is_valid(&of_line, line), "{line}");
        assert_eq!((&line["entry"], &line["head"]), (&json!(1), &head));
    }
    let name = FileName::new(HEAD_FILE).expect("a name");
    let known: Value = serde_json::from_slice(&world.disk.read(&name).expect("read").expect("one")).expect("JSON");
    assert_ne!(known["head"], head, "the choice is an entry after what was stamped");
    assert_eq!(
        recorded(&state),
        [(Action::Backup, None), setting(Action::SettingChanged)]
    );
    // It is of the state folder that a start knows, and nothing is altered.
    drop(state);
    assert_eq!(causes(&world.state()), []);
}

#[test]
fn bkp_4_2_case_16b_without_an_answer_nothing_is_turned_on() {
    let wrong = [Service::Silent, Service::OtherNonce, Service::OtherDigest];
    for (one, other) in wrong
        .into_iter()
        .zip([Service::Silent, Service::OtherDigest, Service::OtherNonce])
    {
        let world = World::new();
        let state = world.state();
        world.write(&state, Action::Backup, Outcome::Done);
        world.does(one, other);
        let refused = world.choose(&state, Chosen::Copy(Kind::Stamps(services())));
        let Err(NotTurnedOn::Unreachable(error)) = refused else {
            unreachable!("{one:?}, {other:?}: {refused:?}")
        };
        assert_eq!(
            (error.key(), error.code()),
            (ErrorKey::SEALS_UNREACHABLE, Some("ORN_BKP_SEALS_UNREACHABLE"))
        );
        assert_eq!(
            (world.lines(), recorded(&state).len()),
            (vec![], 1),
            "nothing is kept nor recorded"
        );
    }
}

#[test]
fn bkp_4_7_case_17b_one_right_answer_is_enough_and_the_other_service_is_named() {
    for (one, other, named) in [
        (Service::Right, Service::Silent, OTHER),
        (Service::OtherDigest, Service::Right, ONE),
    ] {
        let world = World::new();
        let state = world.state();
        world.write(&state, Action::Backup, Outcome::Done);
        world.does(one, other);
        let turned_on = world
            .choose(&state, Chosen::Copy(Kind::Stamps(services())))
            .expect("one is right");
        assert_eq!(turned_on.silent, [named]);
        assert_eq!(world.lines().len(), 1);
    }
}

#[test]
fn bkp_4_4_case_17_a_skipped_copy_is_a_lasting_notice_until_it_is_on_or_not_wanted() {
    let world = World::new();
    let mut following = Following::start(&world, None, None);
    for _ in 0..2 {
        following.follow();
        assert_eq!(causes(&following.state), [Cause::OutsideCopy]);
        world.clock.advance(5 * DAY);
    }
    // "Not wanted" is recorded, and confirmed as any change of it (ACS-3.5).
    assert_eq!(
        world.choose(&following.state, Chosen::NotWanted),
        Ok(TurnedOn::default())
    );
    assert_eq!(
        recorded(&following.state),
        [(Action::ChoiceNotWanted, Some("outside-copy".to_owned()))]
    );
    drop(following);
    let mut following = Following::start(&world, Some(OutsideCopy::NotWanted), None);
    following.follow();
    assert_eq!(causes(&following.state), []);
    drop(following);
    // Turned on in a configuration that does not say where: there is none.
    let mut following = Following::start(&world, Some(OutsideCopy::Timestamp), None);
    following.follow();
    assert_eq!(causes(&following.state), [Cause::OutsideCopy]);
    drop(following);
    let mut following = Following::stamps(&world);
    following.until("the first stamps", |_| world.lines().len() == 2);
    assert_eq!(causes(&following.state), []);
}

#[test]
fn bkp_4_7_it_is_stamped_every_night_with_a_new_entry_and_at_once_after_a_rotation() {
    let world = World::new();
    let mut following = Following::stamps(&world);
    world.write(&following.state, Action::Backup, Outcome::Done);
    following.until("the first one", |_| world.lines().len() == 2);
    following.follow();
    // By day nothing else is asked, whatever is recorded.
    world.write(&following.state, Action::SettingChanged, Outcome::Done);
    world.clock.advance(HOUR);
    assert_eq!(following.asked_now(), 0);
    world.clock.advance(DAY);
    following.until("that of the night", |_| world.lines().len() == 4);
    assert_eq!(world.lines()[2]["entry"], 2);
    // A night without a new entry asks nobody.
    world.clock.advance(DAY);
    assert_eq!(following.asked_now(), 0);
    // What was undone is no rotation.
    world.write(&following.state, Action::KeyRotated, Outcome::Undone);
    assert_eq!(following.asked_now(), 0);
    let mut lines = 4;
    for action in [Action::KeyRotated, Action::Rescue, Action::Restore] {
        world.write(&following.state, action, Outcome::Done);
        lines += 2;
        following.until("at once", |_| world.lines().len() == lines);
        following.follow();
    }
    // `ornis` stopped just after a rotation: the next start does it.
    world.write(&following.state, Action::KeyRotated, Outcome::Done);
    drop(following);
    let mut following = Following::stamps(&world);
    following.until("at the start", |_| world.lines().len() == lines + 2);
    let entries: Vec<u64> = world.lines().iter().filter_map(|line| line["entry"].as_u64()).collect();
    assert!(entries.is_sorted());
}

/// A backup reads the record first, and then the rest of the state folder, which has the stamps.
#[test]
fn bkp_4_7_nothing_is_stamped_while_a_task_runs() {
    let world = World::new();
    let mut following = Following::stamps(&world);
    let journal = FileName::new("task.json").expect("a name");
    world.disk.write(&journal, b"{}").expect("written");
    world.write(&following.state, Action::KeyRotated, Outcome::Done);
    assert_eq!(following.asked_now(), 0);
    world.disk.remove(&journal).expect("removed");
    following.until("once it ended", |_| world.lines().len() == 2);
}

#[test]
fn bkp_4_7_case_17d_three_days_without_an_answer_are_a_notice_that_goes_with_the_next_one() {
    let world = World::new();
    let mut following = Following::stamps(&world);
    following.until("the first one", |_| world.lines().len() == 2);
    following.asked_now();
    world.does(Service::Silent, Service::Silent);
    let last = world.clock.now();
    let is_told = |following: &Following<'_>| {
        let causes = causes(&following.state);
        let stopped = causes
            .iter()
            .any(|cause| matches!(cause, Cause::OutsideCopyStopped { .. }));
        assert!(causes.len() == usize::from(stopped), "{causes:?}");
        stopped
    };
    for _ in 0..70 {
        world.write(&following.state, Action::Backup, Outcome::Done);
        world.clock.advance(HOUR);
        following.follow();
        assert!(!is_told(&following), "before three days");
    }
    world.clock.advance(3 * HOUR);
    following.follow();
    assert!(is_told(&following));
    let zone = Zone::named("America/Bogota").expect("a zone");
    let told = causes(&following.state)[0].message(&zone);
    let expected = Cause::OutsideCopyStopped { since: last }.message(&zone);
    assert_eq!(told, expected, "since the last one");
    // It answers again: tried every hour, without a wait for the night.
    following.asked_now();
    world.does(Service::Silent, Service::Right);
    world.clock.advance(HOUR);
    following.until("the next one", |following| !is_told(following));
    assert_eq!(world.lines().len(), 3);
}

/// Case 17c: a record that was written again with a right chain.
#[test]
fn bkp_4_7_case_17c_and_adm_6_5_a_record_written_again_after_a_stamp_is_a_severe_notice() {
    let world = World::new();
    let state = world.state();
    for _ in 0..3 {
        world.write(&state, Action::Backup, Outcome::Done);
    }
    world.doors(&state).stamps.add(&[]).expect("nothing to add");
    let copies = Copies {
        doors: world.doors(&state),
        kind: Kind::Stamps(services()),
    };
    assert_eq!(copies.copy(), Ok(vec![]));
    drop((state, copies));
    assert_eq!(causes(&world.state()), []);
    // Somebody writes another record, whose chain is right.
    for name in [RECORD_FILE, HEAD_FILE] {
        world
            .disk
            .remove(&FileName::new(name).expect("a name"))
            .expect("removed");
    }
    let state = world.state();
    assert_eq!(causes(&state), [Cause::RecordAltered { entry: 1 }], "it is empty");
    for _ in 0..4 {
        world.write(&state, Action::Upgrade, Outcome::Done);
    }
    drop(state);
    assert_eq!(causes(&world.state()), [Cause::RecordAltered { entry: 3 }]);
    // The line says the new digest, and its token the one of before.
    let new = world.state().record.lock().expect("no panic").head();
    let name = FileName::new(STAMPS_FILE).expect("a name");
    let content = world.disk.read(&name).expect("readable").expect("one");
    let content = String::from_utf8(content).expect("text");
    let old = world.lines()[0]["head"].as_str().expect("a digest").to_owned();
    world
        .disk
        .write(&name, content.replace(&old, &new.1.to_string()).as_bytes())
        .expect("written");
    assert_eq!(causes(&world.state()), [Cause::RecordAltered { entry: 3 }]);
}

#[test]
fn bkp_4_7_what_a_cut_left_of_a_line_spoils_no_other_and_a_line_that_proves_nothing_stops_no_start() {
    let world = World::new();
    let state = world.state();
    world.write(&state, Action::Backup, Outcome::Done);
    let name = FileName::new(STAMPS_FILE).expect("a name");
    let left = b"{\"version\":1,\"entry\":1,\"head\":\"0f\"}\nnothing\n{\"version\":1,\"ent";
    world.disk.write(&name, left).expect("written");
    let copies = Copies {
        doors: world.doors(&state),
        kind: Kind::Stamps(services()),
    };
    assert_eq!(copies.last(), None);
    copies.copy().expect("copied");
    assert_eq!(copies.last(), Some(1));
    let content = world.disk.read(&name).expect("readable").expect("one");
    assert!(content.starts_with(b"{\"version\":1,\"entry\":1,\"head\":\"0f\"}\nnothing\n{\"version\":1,\"entry\":1,"));
    drop((state, copies));
    assert_eq!(causes(&world.state()), []);
    // A disk that takes nothing: it is a failure, and the record goes on.
    let state = world.state();
    let copies = Copies {
        doors: world.doors(&state),
        kind: Kind::Stamps(services()),
    };
    world.disk.fault_at(0, ornis_durable::Fault::Fail);
    assert!(matches!(copies.copy(), Err(NotCopied::Disk(_))));
}

#[test]
fn bkp_4_2_a_folder_has_a_new_file_for_each_head_and_none_is_replaced() {
    let world = World::new();
    let folder = Path::new("/media/copies");
    let state = world.state();
    world.write(&state, Action::Backup, Outcome::Done);
    let chosen = || Chosen::Copy(Kind::Folder(folder.to_owned()));
    // The updater made it, and `ornis` does not see it yet.
    let turned_on = world.choose(&state, chosen()).expect("made");
    assert!(turned_on.waits_for_a_start);
    let asked = world.asked.lock().expect("no panic")[0].clone();
    let expected = json!({ "kind": "allow-folder", "folder": "/media/copies", "usage": "seals" });
    assert_eq!(asked["operation"], expected);
    let copy = SimulatedDisk::new();
    world.folders.connect(folder, copy.clone());
    let copies = Copies {
        doors: world.doors(&state),
        kind: Kind::Folder(folder.to_owned()),
    };
    for entry in 2..4 {
        for _ in 0..2 {
            assert_eq!(copies.copy(), Ok(vec![]));
        }
        assert_eq!(copies.last(), Some(entry));
        let name = |text: &str| FileName::new(text).expect("a name");
        let copied = copy.read(&name(&format!("head-{entry}.json"))).expect("read");
        assert_eq!(copied, world.disk.read(&name(HEAD_FILE)).expect("read"));
        world.write(&state, Action::Backup, Outcome::Done);
    }
    // A file with that name and something else in it stays as it is.
    let planted = FileName::new("head-4.json").expect("a name");
    copy.write(&planted, b"planted").expect("written");
    assert_eq!(
        copies.copy(),
        Err(NotCopied::Disk(DiskError::Failed(ErrorKind::AlreadyExists)))
    );
    assert_eq!(copy.read(&planted), Ok(Some(b"planted".to_vec())));
    // The updater refuses the folder: nothing is turned on.
    let mut world = World::new();
    world.allows = false;
    let state = world.state();
    let refused = world.choose(&state, chosen());
    assert!(
        matches!(refused, Err(NotTurnedOn::Folder(NotAllowed::Refused(..)))),
        "{refused:?}"
    );
    assert_eq!(recorded(&state), []);
}

#[test]
fn acs_3_5_the_confirmation_of_another_action_changes_nothing() {
    let world = World::new();
    let state = world.state();
    let (other, running) = people::World::with(&["ana"], &[]);
    let now: SystemTime = other.clock.now();
    let sign_in = FreshSignIn {
        issuer: people::ISSUER.to_owned(),
        subject: "ana".to_owned(),
        instant: Some(now),
        methods: Some(vec!["phr".to_owned()]),
    };
    let action = ConfirmedAction::RotateKeys;
    let confirmed = running
        .people
        .confirm((action, None), &people::subject("ana"), &sign_in, now);
    let confirmed = confirmed.expect("confirmed");
    let authorized = running.people.authorize(&confirmed, action).expect("authorized");
    let refused = world.doors(&state).choose(authorized, Chosen::NotWanted, &world.clock);
    assert_eq!(refused, Err(NotTurnedOn::Unconfirmed));
    assert_eq!(recorded(&state), []);
}
