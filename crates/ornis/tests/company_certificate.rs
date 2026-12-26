//! The certificate of a company, from the two files of a person to each service (NET-3.6, NET-3.4, DLV-6.6).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-certificates/tests/support/mod.rs"]
mod company;
#[path = "support/domain.rs"]
mod domain;

use company::Authority;
use domain::{ADDRESS, BOTH, Domain, address, locked};
use ornis::domain::{COMPANY_TASK, Company, DomainWatch, Orders, Restarts, ToldOfCompany, certificate_level};
use ornis::network::address::Address;
use ornis::network::{Change, Look, Renewed};
use ornis::state::State;
use ornis_authority::Validity;
use ornis_catalog::{Catalogs, Language};
use ornis_certificates::fingerprint;
use ornis_clock::{Clock, FixedZone, HourOfDay, Zone};
use ornis_configuration::Configuration;
use ornis_durable::{Disk, Fault, MemoryLog, SimulatedDisk};
use ornis_notices::{Cause, CertificateLevel};
use ornis_ports::SimulatedPorts;
use ornis_random::{CountingRandomness, SystemRandomness};
use ornis_record::{Action, Actor, Outcome, Record, TargetMember};
use ornis_schedule::{QuietTime, Work};
use ornis_services::{Phase, ServiceManager};
use ornis_task::{Assistant, Assistants, Engine, Failure, Parameters, TaskError, Waiting};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use zeroize::Zeroizing;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

struct Loading {
    domain: Domain,
    root: Authority,
    disk: SimulatedDisk,
    log: MemoryLog,
}

struct Own(Company);

impl Assistants for Own {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        (identifier == COMPANY_TASK).then(|| self.0.again(parameters)).flatten()
    }
}

type Pair = (String, String);

impl Loading {
    fn new(test: &str) -> Self {
        let (domain, root) = (Domain::new(test), Authority::root("Example root"));
        domain.trust(&root.der);
        Self {
            domain,
            root,
            disk: SimulatedDisk::new(),
            log: MemoryLog::default(),
        }
    }

    fn company(&self) -> Company {
        Company {
            updater: self.domain.updater.clone(),
            roots: Arc::new(locked(&self.domain.updater.roots).clone()),
            clock: Arc::new(self.domain.clock.clone()),
            zone: Arc::new(FixedZone(Zone::named("America/Bogota").expect("a zone"))),
        }
    }

    /// The engine as each start of the program makes it.
    fn engine(&self) -> Engine {
        let (record, _) = Record::open(Arc::new(self.disk.clone())).expect("a record");
        Engine {
            disk: Arc::new(self.disk.clone()),
            clock: Arc::new(self.domain.clock.clone()),
            randomness: Arc::new(SystemRandomness),
            log: Arc::new(self.log.clone()),
            record: Arc::new(Mutex::new(record)),
            waiting: Waiting::default(),
        }
    }

    fn load(&self, (certificate, key): &Pair) -> Result<(), TaskError> {
        let company = self.company();
        let key = Zeroizing::new(key.clone());
        let assistant = company.assistant(&address(), certificate.clone(), key);
        let assistant = assistant.map_err(|failure| TaskError::Refused(vec![failure]))?;
        let engine = self.engine();
        engine.run(&Own(company), &assistant, Actor::ORNIS).map(drop)
    }

    /// Every file of the state folder.
    fn files(&self) -> String {
        let files = self.disk.files().expect("readable").into_iter();
        let read = |name| self.disk.read(&name).expect("readable").expect("a file");
        files
            .map(|(name, _)| String::from_utf8_lossy(&read(name)).into_owned())
            .collect()
    }

    fn chain(&self) -> Option<String> {
        self.domain.updater.chain("ornis")
    }

    /// How the tasks ended, and the certificate of each.
    fn outcomes(&self) -> Vec<(Option<Outcome>, String)> {
        let engine = self.engine();
        let record = locked(&engine.record);
        let entries = record.read(1, 1_000).expect("readable");
        entries
            .iter()
            .filter(|entry| entry.action.known() == Some(Action::CertificateLoaded))
            .map(|entry| {
                let target = &entry.target.known;
                let item = target.get(TargetMember::Item).expect("an item").to_owned();
                (target.outcome(), item)
            })
            .collect()
    }
}

#[test]
fn net_3_6_a_loaded_certificate_is_recorded_and_its_key_is_nowhere_else() {
    let world = Loading::new("load");
    let pair = world.root.leaf(&BOTH);
    world.load(&pair).expect("loaded");
    assert_eq!(world.chain().as_ref(), Some(&pair.0));
    let mark = fingerprint(&pair.0).expect("a certificate");
    assert_eq!(world.outcomes(), [(Some(Outcome::Done), mark)]);
    let secret = pair.1.lines().nth(1).expect("a line");
    let log: String = world.log.lines().iter().map(|line| line.written()).collect();
    assert!(!world.files().contains(secret) && !log.contains(secret) && !log.contains("BEGIN"));
}

#[test]
fn net_3_6_case_6b_each_cause_has_its_text_and_nothing_changes() {
    let world = Loading::new("causes");
    let first = world.root.leaf(&BOTH);
    world.load(&first).expect("loaded");
    let key = rcgen::KeyPair::generate().expect("a key");
    let ended = world.root.leaf_with(&BOTH, &key, (2024, 2025));
    let (short, stranger) = (world.root.leaf(&[ADDRESS]), Authority::root("Another").leaf(&BOTH));
    let catalogs = Catalogs::read().expect("the catalogs");
    let english = catalogs.of(Language::ENGLISH).expect("a catalog");
    for (wrong, text) in [
        (
            ("nothing".to_owned(), first.1.clone()),
            "The certificate or its key cannot be read.",
        ),
        (
            (first.0.clone(), short.1.clone()),
            "The key is not the one of this certificate.",
        ),
        (
            short,
            "The certificate does not include the address id.ornis.example.com.",
        ),
        (
            (ended, key.serialize_pem()),
            "The certificate is valid only from 2023-12-31 to 2024-12-31.",
        ),
        (
            stranger,
            "The certificate is missing the ones that prove who issued it.",
        ),
    ] {
        let Err(TaskError::Refused(failures)) = world.load(&wrong) else {
            unreachable!("refused: {text}")
        };
        let [Failure::Error(error)] = failures.as_slice() else {
            unreachable!("{failures:?}")
        };
        let shown = english.render_error(error);
        assert_eq!(shown.happened, format!("{text} Nothing changed."));
        assert!(shown.line().ends_with("[ORN_NET_CERTIFICATE_INVALID]") && !shown.next.contains('{'));
        assert_eq!(world.chain().as_ref(), Some(&first.0));
    }
    assert_eq!(world.outcomes().len(), 1, "what changed nothing is not recorded");
}

#[test]
fn arc_2_3_and_arc_4_4_a_load_cut_or_failed_at_every_write_is_wholly_done_or_wholly_undone() {
    for fault in [
        Fault::Fail,
        Fault::FillAfter(0),
        Fault::RefuseAfter(3),
        Fault::CutAfter(0),
        Fault::CutAfter(40),
    ] {
        for call in 0.. {
            assert!(call < 60, "it never ends");
            let world = Loading::new("faults");
            let (first, second) = (world.root.leaf(&BOTH), world.root.leaf(&BOTH));
            world.load(&first).expect("loaded");
            let before = world.disk.calls();
            world.disk.fault_at(call, fault);
            let done = world.load(&second);
            let is_reached = world.disk.calls() - before > call;
            world.disk.work_again();
            world.disk.make_room();
            world.disk.start_again();
            let when = format!("{fault:?} at {call}: {done:?}");
            world.engine().recover(&Own(world.company())).expect("settled");
            let (outcomes, chain) = (world.outcomes(), world.chain());
            let is_new = chain.as_ref() == Some(&second.0);
            assert!(is_new || chain.as_ref() == Some(&first.0), "{when}");
            // The record says which, when the task got so far as to begin.
            let of_second = outcomes.iter().skip(1).map(|(outcome, _)| *outcome).collect::<Vec<_>>();
            let says_done = of_second.iter().any(|outcome| *outcome != Some(Outcome::Undone));
            assert_eq!(says_done, is_new, "{when}: {of_second:?}");
            assert!(
                !world.files().contains(second.1.lines().nth(1).expect("a line")),
                "{when}"
            );
            if !is_reached {
                break;
            }
        }
    }
}

#[test]
fn arc_2_3_a_load_whose_answer_never_came_is_undone() {
    let world = Loading::new("silent");
    let (first, second) = (world.root.leaf(&BOTH), world.root.leaf(&BOTH));
    world.load(&first).expect("loaded");
    *locked(&world.domain.updater.silent) = Some("certificate");
    assert!(matches!(world.load(&second), Err(TaskError::Undone(_))));
    assert_eq!(world.chain(), Some(first.0));
}

impl Loading {
    fn watch(&self) -> DomainWatch {
        let text = "installation.name = \"tejidos\"\ninstallation.devices = \"other_devices\"\n\
                    address.kind = \"company_certificate\"\naddress.domain = \"ornis.example.com\"\n";
        let configuration = Configuration::parse(text.as_bytes()).expect("a configuration");
        assert_eq!(Address::of(&configuration), None, "it has no local authority");
        DomainWatch::new(
            (Address::of_domain(&configuration).expect("an address"), address()),
            self.domain.office(),
            Arc::new(SimulatedPorts::default()),
            Arc::new(self.domain.clock.clone()),
            Arc::new(CountingRandomness::starting_at(0)),
        )
    }
}

fn renewed(changes: Vec<Change>) -> Vec<Renewed> {
    let renewed = changes.into_iter().filter_map(|change| match change {
        Change::Renewed(renewed) => Some(renewed),
        _ => None,
    });
    renewed.collect()
}

#[test]
fn net_3_6_every_service_has_the_one_certificate_and_a_new_one_reaches_them_all() {
    let world = Loading::new("share");
    let mut watch = world.watch();
    assert_eq!(renewed(watch.look()), [], "nothing was loaded");
    // The rules of the firewall, without a root to trust, and never port 80 nor that of the names (NET-3.3, NET-4.5).
    let operations = world.domain.updater.operations();
    assert_eq!(
        (&operations[0]["kind"], &operations[0]["root"], &operations[0]["ports"]),
        (
            &json!("prepare-address"),
            &json!(null),
            &json!([443, 8443, 9443, 10443, 7443])
        )
    );
    let pairs = [world.root.leaf(&BOTH), world.root.leaf(&BOTH)];
    for (number, pair) in pairs.iter().enumerate() {
        world.load(pair).expect("loaded");
        // The console asks for a look at once; without it, the next one is in an hour.
        world.domain.clock.advance(Duration::from_secs(3601));
        let found = renewed(watch.look());
        let owners: Vec<&str> = found.iter().map(|renewed| renewed.owner.as_str()).collect();
        assert_eq!(owners, ["accipiter", "ceyx"]);
        assert!(found.iter().all(|renewed| renewed.before.is_some() == (number > 0)));
        for owner in owners {
            assert_eq!(world.domain.updater.chain(owner).as_ref(), Some(&pair.0));
        }
        assert_eq!(renewed(watch.look()), []);
    }
}

#[test]
fn dlv_6_6_a_company_certificate_that_a_cut_left_untold_is_told_at_the_next_start_and_then_no_more() {
    let world = Loading::new("untold");
    world.load(&world.root.leaf(&BOTH)).expect("loaded");
    let state: Arc<dyn Disk> = Arc::new(SimulatedDisk::new());
    let start = || {
        let orders = Orders::read(state.as_ref()).expect("the orders");
        let clock = Arc::new(world.domain.clock.clone());
        world
            .watch()
            .with_told(ToldOfCompany::new(state.clone(), orders, clock))
    };
    assert_eq!(renewed(start().look()).len(), 2);
    // The program ended here: the next one tells both again, with the end of what they had before, which was nothing.
    let ends = |renewed: Vec<Renewed>| -> Vec<_> { renewed.iter().map(|renewed| renewed.before).collect() };
    let mut watch = start();
    assert_eq!(ends(renewed(watch.look())), [None; 2]);
    world.domain.clock.advance(Duration::from_secs(3601));
    assert_eq!(renewed(watch.look()), []);
    assert_eq!(renewed(start().look()), [], "it was surely done");
    // The next one replaces it.
    world
        .load(&world.root.leaf_with_new_key(&BOTH, (2026, 2030)))
        .expect("loaded");
    assert_eq!(renewed(start().look()).len(), 2);
    assert_eq!(ends(renewed(start().look())), [Some(company_end()); 2]);
}

#[test]
fn net_3_4_and_net_3_6_the_notices_of_a_company_certificate_come_at_one_third_and_at_seven_days() {
    let world = Loading::new("notices");
    world.load(&world.root.leaf(&BOTH)).expect("loaded");
    let start = world.domain.clock.now();
    let end = company_end();
    let mut watch = world.watch();
    let life = Validity {
        not_before: end - 730 * DAY,
        not_after: end,
    };
    for (left, level) in [
        (244, None),
        (243, Some(CertificateLevel::LastThird)),
        (8, Some(CertificateLevel::LastThird)),
        (7, Some(CertificateLevel::Ending)),
        (0, Some(CertificateLevel::Ending)),
    ] {
        let now = end - left * DAY;
        world
            .domain
            .clock
            .advance(now.duration_since(world.domain.clock.now()).expect("later"));
        assert_eq!(certificate_level(life, now), level, "{left}");
        let found = watch.look().into_iter().find_map(|change| match change {
            Change::Found(Cause::CompanyCertificate { level, end }) => Some((level, end)),
            _ => None,
        });
        assert_eq!(found, level.map(|level| (level, end)), "{left}");
    }
    assert!(start < end);
}

/// The end of the leaves of the tests: 1 January 2028, from 1 January 2026.
fn company_end() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_830_297_600)
}

/// The services that take a new certificate, with the schedule that a new start reads again.
struct Taking {
    world: Domain,
    restarts: Restarts,
    disk: SimulatedDisk,
    state: State,
}

/// The restart of Ceyx, as the schedule names it.
const CEYX: Work = Work {
    identifier: "certificate-ceyx",
    pauses: true,
    every_days: 1,
};

fn state_of(disk: &SimulatedDisk, world: &Domain) -> State {
    State::open(Arc::new(disk.clone()), &world.clock).expect("a state")
}

impl Taking {
    fn new(test: &str) -> Self {
        let (world, disk) = (Domain::new(test), SimulatedDisk::new());
        Self {
            restarts: Restarts::new(world.office(), Arc::new(SystemRandomness)),
            state: state_of(&disk, &world),
            world,
            disk,
        }
    }

    /// The program ends and starts again.
    fn start_again(self) -> Self {
        let Self { world, disk, state, .. } = self;
        drop(state);
        Self {
            restarts: Restarts::new(world.office(), Arc::new(SystemRandomness)),
            state: state_of(&disk, &world),
            world,
            disk,
        }
    }

    fn look(&mut self, renewed: &[(&str, Option<SystemTime>)], now: SystemTime) {
        let zone = Zone::named("UTC").expect("a zone");
        let quiet = QuietTime {
            hour: HourOfDay::parse("02:30").expect("an hour"),
            zone: &zone,
        };
        let renewed: Vec<_> = renewed
            .iter()
            .map(|(owner, before)| Renewed {
                owner: (*owner).to_owned(),
                before: *before,
            })
            .collect();
        self.restarts.follow(&renewed, &mut self.state, now, quiet);
    }

    /// What was asked of the services since the last time.
    fn asked(&self) -> Vec<String> {
        let operations = self.world.updater.operations().into_iter();
        let services = operations.filter(|operation| operation["kind"] == "service");
        let text = |value: &serde_json::Value| value.as_str().expect("text").to_owned();
        services
            .map(|operation| format!("{} {}", text(&operation["action"]), text(&operation["service"])))
            .collect()
    }

    /// Look at `now` until what was asked is `expected` and Ceyx took its certificate, and then some times more.
    fn end(&mut self, now: SystemTime, expected: &[&str]) {
        let mut asked = Vec::new();
        let ends = Instant::now() + Duration::from_secs(30);
        let mut more = 0;
        while more < 10 {
            self.look(&[], now);
            asked.extend(self.asked());
            let is_over = expected.is_empty() || asked.len() >= expected.len() && !self.is_waiting();
            more += usize::from(is_over);
            assert!(Instant::now() < ends, "{asked:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(asked, expected);
    }

    fn is_waiting(&self) -> bool {
        self.state.memory.knows(&CEYX)
    }
}

const RESTART: &str = "restart ornis-ceyx";
/// From 08:00 to the quiet hour of the next day.
const TO_NIGHT: Duration = Duration::from_secs(18 * 3600 + 1800);

#[test]
fn dlv_6_6_a_signal_goes_at_once_and_a_restart_waits_for_the_quiet_hour() {
    let mut taking = Taking::new("restarts");
    // 15 January 2027, 08:00 in UTC.
    let now = taking.world.clock.now();
    let later = Some(now + 30 * DAY);
    taking.look(&[("accipiter", later), ("ceyx", later), ("ornis", later)], now);
    assert_eq!(taking.asked(), ["reload ornis-accipiter"]);
    // `ornis` starts again meanwhile, and the restart is not forgotten.
    let mut taking = taking.start_again();
    let night = now + TO_NIGHT;
    taking.end(night - Duration::from_secs(60), &[]);
    taking.end(night, &[RESTART]);
    taking.end(night + DAY, &[]);
    // One that shows a certificate that ends before the quiet hour does not wait for it, nor one that had none.
    for before in [Some(now), None] {
        taking.look(&[("ceyx", before)], now);
        taking.end(now, &[RESTART]);
    }
    // One that does not run reads it when it starts, and one that a task holds is left to its task.
    taking.world.becomes("ornis-ceyx", Phase::Stopped);
    taking.look(&[("ceyx", None)], now);
    taking.end(now, &[]);
    assert!(!taking.is_waiting());
}

#[test]
fn dlv_6_6_a_restart_that_was_refused_is_tried_again_until_the_service_started() {
    let mut taking = Taking::new("refused");
    let now = taking.world.clock.now();
    *locked(&taking.world.updater.fails) = 3;
    taking.look(&[("ceyx", Some(now + 30 * DAY))], now);
    let night = now + TO_NIGHT;
    taking.end(night, &[RESTART; 4]);
    assert!(!taking.is_waiting());
    // One that was stopped and did not start again does not stay so.
    *locked(&taking.world.updater.fails) = 1;
    taking.look(&[("ceyx", None)], now);
    taking.world.becomes("ornis-ceyx", Phase::Stopped);
    taking.end(now, &[RESTART; 2]);
    // A signal that was refused is sent again.
    *locked(&taking.world.updater.fails) = 1;
    taking.look(&[("accipiter", Some(now + 30 * DAY))], now);
    taking.look(&[], now);
    taking.end(now, &["reload ornis-accipiter"; 2]);
}

#[test]
fn dlv_6_6_on_a_computer_that_sleeps_every_night_no_service_shows_a_certificate_that_ended() {
    let mut taking = Taking::new("asleep");
    let now = taking.world.clock.now();
    // The older of two certificates counts, because the service shows it.
    taking.look(&[("ceyx", Some(now + 5 * DAY))], now);
    taking.look(&[("ceyx", Some(now + 60 * DAY))], now + Duration::from_secs(60));
    for day in 0..5 {
        // Every day it starts at 08:00.
        taking = taking.start_again();
        taking.end(now + day * DAY, &[]);
    }
    let mut taking = taking.start_again();
    taking.end(now + 5 * DAY, &[RESTART]);
    assert!(!taking.is_waiting());
}

#[test]
fn dlv_6_6_a_service_that_is_starting_or_of_which_nobody_knows_is_not_forgotten() {
    let mut taking = Taking::new("starting");
    let now = taking.world.clock.now();
    let name = Domain::name("ornis-ceyx");
    let ceyx: Vec<_> = taking.world.manager.installed();
    let ceyx: Vec<_> = ceyx.into_iter().filter(|service| service.name == name).collect();
    // The manager says that it knows nothing of it.
    taking.world.manager.remove(&ceyx).expect("removed");
    taking.look(&[("ceyx", None)], now);
    assert!(taking.is_waiting());
    taking.world.manager.install(&ceyx).expect("installed");
    taking.world.becomes("ornis-ceyx", Phase::Starting);
    taking.end(now, &[]);
    assert!(taking.is_waiting());
    taking.world.becomes("ornis-ceyx", Phase::Running);
    taking.end(now, &[RESTART]);
    assert!(!taking.is_waiting());
}

#[test]
fn dlv_6_6_a_certificate_that_comes_during_the_restart_asks_for_another() {
    let mut taking = Taking::new("during");
    let now = taking.world.clock.now();
    let updater = taking.world.updater.clone();
    let busy = locked(&updater.busy);
    taking.look(&[("ceyx", None)], now);
    taking.look(&[("ceyx", Some(now + 30 * DAY))], now);
    drop(busy);
    taking.end(now, &[RESTART; 2]);
    assert!(!taking.is_waiting());
}
