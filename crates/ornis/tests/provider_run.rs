//! The bundled provider as `ornis` runs it (IDP-4.4, IDP-4.7, IDP-4.10): its settings, its starts, its new
//! folder, and its preparation with a failure and a cut at every step.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/host.rs"]
mod host;

use host::{SimulatedHost, address, run};
use ornis::identity::{Preparing, ProviderPhase, ProviderRun, RunError, client_secret};
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_clock::ManualClock;
use ornis_durable::{Disk, FileName, MemoryLog, SimulatedDisk};
use ornis_identity::{
    Answered, Plan, Preparation, ProviderError, ProviderFault, Secret, SimulatedProvider, console_client,
};
use ornis_module::PROVIDER_SETTINGS;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, ProgramActor, Record, Target};
use ornis_task::{Assistant, Assistants, Engine, Parameters, TaskError, Waiting};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

fn task() -> TaskIdentifier {
    TaskIdentifier::parse("000102030405060708090a0b0c0d0e0f").expect("an identifier")
}

/// A provider that is on and has settings.
fn started(host: &SimulatedHost) -> ProviderRun {
    let run = run(host, address());
    run.restart(task(), false).expect("started");
    host.asked();
    run
}

#[test]
fn idp_4_4_idp_4_7_in_a_preparation_only_this_computer_reaches_it() {
    let host = SimulatedHost::default();
    let run = run(&host, address());
    for (in_preparation, listens) in [(true, "127.0.0.1"), (false, "0.0.0.0")] {
        run.restart(task(), in_preparation).expect("started");
        assert_eq!(host.asked(), ["stop", "configure", "start"]);
        assert_eq!(host.setting("HOST").as_deref(), Some(listens));
        assert_eq!(host.setting("STATIC_API_KEY_FILE").is_some(), in_preparation);
        assert_eq!(host.setting("UI_CONFIG_DISABLED").as_deref(), Some("true"));
        assert_eq!(
            host.setting("OUTBOUND_ALLOWED_HOSTS_BACKCHANNEL_LOGOUT").as_deref(),
            Some("office.local")
        );
        // What the updater gives is not here, and nothing here is a secret.
        assert!(host.setting("DB_CONNECTION_STRING").is_none() && host.setting("STATIC_API_KEY").is_none());
    }
}

/// Every name that the adapter gives is one that the updater allows or gives itself.
#[test]
fn idp_4_7_the_updater_allows_every_setting_of_the_release() {
    let host = SimulatedHost::default();
    run(&host, address()).restart(task(), true).expect("started");
    let given: BTreeSet<&str> = PROVIDER_SETTINGS
        .into_iter()
        .filter(|name| host.setting(name).is_some())
        .collect();
    assert_eq!(given.len(), PROVIDER_SETTINGS.len(), "{:?}", PROVIDER_SETTINGS);
}

/// Case 5p: its port is taken, once and then for ever.
#[test]
fn idp_4_7_case_5p_another_port_is_chosen_when_it_does_not_start() {
    let host = SimulatedHost::default();
    let run = started(&host);
    let first = host.setting("CLUSTER_PORT");
    host.starts([ProviderPhase::Stopped, ProviderPhase::Stopped]);
    host.becomes(ProviderPhase::Stopped);
    assert_eq!(run.look(task()), Ok(true));
    assert_eq!(host.asked().iter().filter(|asked| *asked == "start").count(), 3);
    let port: u16 = host.setting("CLUSTER_PORT").expect("a port").parse().expect("a number");
    assert!((20_000..32_768).contains(&port));
    assert_ne!(first, host.setting("CLUSTER_PORT"));
    host.starts([ProviderPhase::Stopped; 10]);
    host.becomes(ProviderPhase::Stopped);
    assert_eq!(run.look(task()), Err(RunError::Silent));
}

/// Case 5q: ended by force, it has a new folder, once for each start of `ornis`.
#[test]
fn idp_4_7_case_5q_case_5r_its_folder_is_renewed_once() {
    let host = SimulatedHost::default();
    let run = started(&host);
    host.becomes(ProviderPhase::Locked);
    assert_eq!(run.look(task()), Ok(true));
    assert_eq!(host.asked(), ["stop", "renew"]);
    host.becomes(ProviderPhase::Locked);
    assert_eq!(run.look(task()), Ok(false), "never twice");
    assert!(host.asked().is_empty());
    // Another start of `ornis` may try again. While a task starts it, it is the same.
    let run = self::run(&host, address());
    host.starts([ProviderPhase::Locked]);
    assert_eq!(run.restart(task(), false), Ok(()));
    assert_eq!(host.asked(), ["stop", "configure", "start", "stop", "renew"]);
    // An updater that did not do it leaves it as it is, and says so.
    let run = self::run(&host, address());
    host.becomes(ProviderPhase::Locked);
    host.fail(Some("renew"));
    assert!(matches!(run.look(task()), Err(RunError::Office(_))));
}

#[test]
fn idp_3_2_idp_4_2_it_follows_the_release_and_one_that_is_off_is_left_alone() {
    let host = SimulatedHost::default();
    let off = run(&host, address());
    assert_eq!(off.look(task()), Ok(false));
    assert!(host.asked().is_empty());
    let same = started(&host);
    assert_eq!(same.look(task()), Ok(true));
    assert!(host.asked().is_empty(), "nothing changed");
    let mut other = address();
    other.notified.insert("office-ai.local".to_owned());
    assert_eq!(run(&host, other).look(task()), Ok(true));
    assert_eq!(host.asked(), ["stop", "configure", "start"]);
    host.becomes(ProviderPhase::Starting);
    assert_eq!(same.look(task()), Ok(false));
    assert!(host.asked().is_empty(), "it only waits");
}

/// The provider in a preparation: its key is the one that its service has.
struct Prepared {
    host: SimulatedHost,
    provider: SimulatedProvider,
    key: Secret,
}

impl Preparation for Prepared {
    fn prepare(&self, plan: &Plan) -> Answered<()> {
        let is_right = self.host.key().as_deref() == Some(self.key.expose());
        let is_closed = self.host.setting("HOST").as_deref() == Some("127.0.0.1");
        if is_right && is_closed && self.host.phase_is_ready() {
            self.provider.prepare(plan)
        } else {
            Err(ProviderError::Refused(401))
        }
    }
}

trait IsReady {
    fn phase_is_ready(&self) -> bool;
}

impl IsReady for SimulatedHost {
    fn phase_is_ready(&self) -> bool {
        ornis::identity::ProviderHost::phase(self) == ProviderPhase::Ready
    }
}

struct World {
    host: SimulatedHost,
    provider: SimulatedProvider,
    state: SimulatedDisk,
    secrets: SimulatedDisk,
    clock: ManualClock,
}

struct One(Preparing);

impl One {
    fn assistant(&self, was_off: bool) -> Assistant {
        Assistant {
            identifier: "invented",
            parameters: Parameters::from([("off".to_owned(), was_off.to_string())]),
            action: Action::KeyRotated,
            target: Target::new(),
            steps: self.0.steps(was_off).into(),
            room: Vec::new(),
            expected: Duration::from_secs(60),
            finish_from: 2,
        }
    }
}

impl Assistants for One {
    fn build(&self, _: &str, parameters: &Parameters) -> Option<Assistant> {
        Some(self.assistant(parameters.get("off")?.parse().ok()?))
    }
}

impl World {
    fn new() -> Self {
        let clock = ManualClock::at(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000));
        Self {
            host: SimulatedHost::default(),
            provider: SimulatedProvider::new(Arc::new(clock.clone())),
            state: SimulatedDisk::new(),
            secrets: SimulatedDisk::new(),
            clock,
        }
    }

    fn preparing(&self) -> One {
        let (host, provider) = (self.host.clone(), self.provider.clone());
        One(Preparing {
            run: Arc::new(run(&host, address())),
            preparation: Arc::new(move |key| {
                Box::new(Prepared {
                    host: host.clone(),
                    provider: provider.clone(),
                    key,
                })
            }),
            provider: Arc::new(self.provider.clone()),
            plan: Arc::new(|secret| Plan {
                administration_secret: secret,
                token_minutes: 5,
                interfaces: Vec::new(),
                clients: vec![console_client("https://office-admin.local:7443")],
            }),
            secrets: Arc::new(self.secrets.clone()),
            randomness: Arc::new(SystemRandomness),
            told: Arc::new(|_| ErrorMessage::new(ErrorKey::SERVICE_DOWN, None)),
        })
    }

    fn engine(&self) -> Engine {
        let disk = Arc::new(self.state.clone());
        let (record, _) = Record::open(disk.clone()).expect("a record");
        Engine {
            disk,
            clock: Arc::new(self.clock.clone()),
            randomness: Arc::new(SystemRandomness),
            log: Arc::new(MemoryLog::default()),
            record: Arc::new(Mutex::new(record)),
            waiting: Waiting::default(),
        }
    }

    fn prepare(&self, was_off: bool) -> Result<(), TaskError> {
        let engine = self.engine();
        let done = engine.run(
            &self.preparing(),
            &self.preparing().assistant(was_off),
            Actor::Program(ProgramActor::Ornis),
        );
        done.map(drop)
    }

    /// Everybody reaches it, with its page of the first administrator closed and no key left.
    fn is_open(&self) -> bool {
        self.host.setting("HOST").as_deref() == Some("0.0.0.0")
    }

    fn has_a_key(&self) -> bool {
        self.host.key().is_some() || self.host.setting("STATIC_API_KEY_FILE").is_some()
    }
}

#[test]
fn idp_4_4_idp_4_8_idp_4_10_the_preparation_ends_with_no_key_and_everything_written() {
    let world = World::new();
    world.prepare(true).expect("prepared");
    let asked = world.host.asked();
    assert_eq!(
        asked,
        [
            "on",
            "leaf",
            "key",
            "stop",
            "configure",
            "start",
            "no key",
            "stop",
            "configure",
            "start"
        ]
    );
    assert!(world.is_open() && !world.has_a_key());
    let secret = client_secret(&world.secrets).expect("readable").expect("kept");
    let plan = world.provider.plan().expect("written");
    assert_eq!(plan.administration_secret, secret);
    // A rotation or a restore: the same secret, another key.
    world.prepare(false).expect("prepared again");
    assert_eq!(client_secret(&world.secrets).expect("readable"), Some(secret));
    assert!(world.is_open() && !world.has_a_key());
}

/// Whatever fails, nobody but this computer reached a provider whose page of the first administrator is open.
#[test]
fn idp_4_10_case_5g_a_failure_at_every_step_never_opens_an_unprepared_provider() {
    for fails in ["on", "leaf", "key", "configure", "start", "stop", "no key"] {
        let world = World::new();
        world.host.fail(Some(fails));
        assert!(world.prepare(true).is_err(), "{fails}");
        assert!(!world.is_open() || world.provider.plan().is_some(), "{fails}");
        // It is repaired, and the next start of `ornis` settles what is left; then it works.
        world.host.fail(None);
        let _settled = world.engine().recover(&world.preparing());
        assert!(!world.has_a_key(), "{fails}");
        assert!(!world.is_open() || world.provider.plan().is_some(), "{fails}");
        world.prepare(!world.host.is_on()).expect("prepared");
        assert!(world.is_open() && !world.has_a_key(), "{fails}");
    }
    let calls = World::new();
    calls.prepare(true).expect("prepared");
    let calls = calls.provider.calls();
    assert!(calls > 10, "{calls}");
    for call in 1..=calls {
        let world = World::new();
        world.provider.fail_at(call, ProviderFault::Before);
        assert!(world.prepare(true).is_err(), "{call}");
        assert!(!world.is_open() && !world.has_a_key(), "{call}");
    }
}

/// A preparation that was undone leaves nothing of a provider that was off, and the one that worked goes on.
#[test]
fn idp_4_2_idp_4_4_what_is_undone_is_as_before() {
    let world = World::new();
    world.provider.fail_at(1, ProviderFault::Before);
    assert!(matches!(world.prepare(true), Err(TaskError::Undone(_))));
    assert!(!world.host.is_on() && client_secret(&world.secrets).expect("readable").is_none());
    world.prepare(true).expect("prepared");
    let secret = client_secret(&world.secrets).expect("readable");
    world.host.asked();
    world.provider.fail_at(1, ProviderFault::Before);
    assert!(matches!(world.prepare(false), Err(TaskError::Undone(_))));
    assert!(world.host.is_on() && world.is_open() && !world.has_a_key());
    assert_eq!(client_secret(&world.secrets).expect("readable"), secret);
}

/// A cut at each write of the task, and the next start of `ornis`.
#[test]
fn arc_2_3_idp_4_4_a_cut_at_every_write_is_finished_or_undone() {
    let mut reached = 0;
    for call in 0.. {
        let world = World::new();
        world.state.fault_at(call, ornis_durable::Fault::CutAfter(0));
        if world.prepare(true).is_ok() && world.state.calls() <= call {
            break;
        }
        reached = call;
        world.state.start_again();
        let _left = world.engine().recover(&world.preparing());
        assert!(!world.has_a_key(), "{call}");
        assert!(!world.is_open() || world.provider.plan().is_some(), "{call}");
        world.prepare(!world.host.is_on()).expect("prepared");
        assert!(world.is_open() && !world.has_a_key(), "{call}");
    }
    assert!(reached > 10, "{reached}");
}

#[test]
fn eng_1_15_the_secret_of_ornis_is_only_in_its_secret_folder() {
    let world = World::new();
    world.prepare(true).expect("prepared");
    let secret = client_secret(&world.secrets).expect("readable").expect("kept");
    for (name, _) in world.state.files().expect("readable") {
        let bytes = world.state.read(&name).expect("readable").unwrap_or_default();
        assert!(!String::from_utf8_lossy(&bytes).contains(secret.expose()), "{name:?}");
    }
    let name = FileName::new("provider-client-secret").expect("a name");
    assert!(world.secrets.read(&name).expect("readable").is_some());
}
