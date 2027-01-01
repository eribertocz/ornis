//! The console over an invented installation: its people, its provider, its backups and its services are in memory, and what is
//! between them and the browser is the program.
#![allow(
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "restores.rs"]
pub mod restores;
#[path = "signing.rs"]
pub mod signing;

use ornis::backup::RunningBackups;
use ornis::console::{
    BegunTasks, Behind, Bundled, Desk, Pieces, Reached, Shown, SimulatedProbe, Surroundings, Tasks, Told,
};
use ornis::identity::PeopleWatch;
use ornis::seals::{RunningSeals, SealWishes};
use ornis::state::State;
use ornis_catalog::{Catalogs, Language};
use ornis_clock::{Clock, FixedZone, HourOfDay, ManualClock, Zone};
use ornis_configuration::Configuration;
use ornis_console::{Answer, Asked, Console, Files, Site};
use ornis_durable::{Disk, FileName, MemoryLog};
use ornis_notices::{Cause, Person, Role, Viewer};
use ornis_random::{SystemRandomness, TaskIdentifier};
use restores::rotating::backups::put;
use restores::{ISSUER, Running, World};
use serde_json::Value;
use signing::Provider;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// How long a service of the tests may take to be ready.
const PATIENCE: Duration = Duration::from_millis(600);
pub const HOST: &str = "tejidos-admin.local:7443";
pub const ORIGIN: &str = "https://tejidos-admin.local:7443";

/// The program while it follows the installation: what it does with the notices, in a thread as in `ornis run`.
struct Program {
    has_ended: Arc<AtomicBool>,
    /// How many times it looked at the notices.
    looks: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Program {
    fn drop(&mut self) {
        self.has_ended.store(true, Ordering::SeqCst);
        let ended = self.thread.take().expect("it began once").join();
        assert!(ended.is_ok() || std::thread::panicking());
    }
}

pub struct Bench {
    pub console: Arc<Console<Reached>>,
    pub behind: Arc<Behind>,
    pub provider: Provider,
    pub probe: SimulatedProbe,
    pub clock: ManualClock,
    pub world: World,
    pub running: Running,
    pub state: Arc<Mutex<State>>,
    pub log: MemoryLog,
    program: Program,
}

/// A browser: its cookies, and the token of its session.
#[derive(Clone, Default)]
pub struct Browser {
    pub cookies: Vec<(String, String)>,
    pub token: String,
}

pub fn order() -> String {
    TaskIdentifier::draw(&SystemRandomness).expect("random").to_string()
}

/// Put the header `name` in the place of the one that was there.
pub fn set(asked: &mut Asked, name: &str, value: &str) {
    asked.headers.retain(|(known, _)| known != name);
    asked.headers.push((name.to_owned(), value.to_owned()));
}

pub fn body(answer: &Answer) -> Value {
    serde_json::from_slice(answer.body()).unwrap_or(Value::Null)
}

impl Browser {
    pub fn asks(&self, method: &str, target: &str) -> Asked {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut asked = Asked {
            method: method.to_owned(),
            path: path.to_owned(),
            query: query.to_owned(),
            ..Asked::default()
        };
        let cookies: Vec<String> = self
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        for (name, value) in [("host", HOST), ("cookie", &cookies.join("; "))] {
            set(&mut asked, name, value);
        }
        if method != "GET" {
            for (name, value) in [
                ("origin", ORIGIN),
                ("ornis-session", &self.token),
                ("ornis-order", &order()),
            ] {
                set(&mut asked, name, value);
            }
        }
        asked
    }

    pub fn take(&mut self, answer: &Answer) {
        for (_, value) in answer.headers.iter().filter(|(name, _)| *name == "set-cookie") {
            let (name, rest) = value.split_once('=').expect("a cookie");
            self.cookies.retain(|(known, _)| known != name);
            if !value.contains("Max-Age=0") {
                let value = rest.split(';').next().unwrap_or_default();
                self.cookies.push((name.to_owned(), value.to_owned()));
            }
        }
    }
}

/// `subject`, an administrator, as who sees the notices.
pub fn viewer(subject: &str) -> Viewer {
    Viewer {
        person: Person {
            issuer: ISSUER.to_owned(),
            subject: subject.to_owned(),
        },
        roles: [Role::Administrator].into(),
    }
}

impl Bench {
    /// One whose administrator is Eva.
    pub fn new(test: &str) -> Self {
        Self::of(World::new(&format!("console-{test}")))
    }

    /// The one of `world`, that starts now.
    pub fn of(world: World) -> Self {
        Self::at(world, "tejidos-admin.local", Files::default())
    }

    /// The same at the name `host`, with the pages of `files`.
    pub fn at(world: World, host: &str, files: Files) -> Self {
        Self::with(world, (host, files), Default::default())
    }

    /// The same, that remembers what `kept` says of the run before.
    pub fn with(world: World, (host, files): (&str, Files), kept: (BegunTasks, Arc<Shown>)) -> Self {
        host_services(&world);
        let running = world.start();
        let origin = format!("https://{host}:7443");
        let clock = world.rotating.computer.clock.clone();
        let disk: Arc<dyn Disk> = Arc::new(world.rotating.computer.state.clone());
        let mut state = State::open(disk, &clock).expect("the state");
        let log = MemoryLog::default();
        let engine = ornis_task::Engine {
            log: Arc::new(log.clone()),
            ..running.engine.clone()
        };
        // One program has one record.
        state.record = engine.record.clone();
        let state = Arc::new(Mutex::new(state));
        let zone = Zone::named("America/Bogota").expect("a zone");
        let hour = HourOfDay::parse("02:00").expect("an hour");
        let backups = {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            let started =
                RunningBackups::start(running.backups.clone(), engine.clone(), (hour, None), &mut state, &zone);
            started.expect("a thread")
        };
        let maker = backups.maker();
        let provider = Provider::new(ISSUER, ornis_identity::CONSOLE_CLIENT, Arc::new(clock.clone()));
        let entrance = Bundled::new(
            running.people(),
            Arc::new(provider.clone()),
            &origin,
            Arc::new(clock.clone()),
        );
        let (probe, desk) = (SimulatedProbe::default(), Desk::default());
        let office = running.backups.doors.office.clone();
        let configuration = Configuration::of_folder(&world.configuration).expect("a configuration");
        let seals = RunningSeals::new(configuration.seals.outside_copy, None, hour, Arc::new(clock.clone()));
        let behind = Behind {
            doors: Surroundings {
                clock: Arc::new(clock.clone()),
                zone: Arc::new(FixedZone(zone)),
                randomness: Arc::new(SystemRandomness),
            },
            facts: Told {
                organization: "tejidos".to_owned(),
                dashboards: "https://tejidos.local".to_owned(),
                language: Language::of_code("es").expect("a language"),
            },
            entrance: Box::new(entrance),
            pieces: Pieces::new(
                office.services.clone(),
                Arc::new(probe.clone()),
                Arc::new(clock.clone()),
            ),
            office,
            tasks: Tasks::new(engine.disk.clone(), Arc::new(clock.clone()), kept.0),
            engine,
            backups: Some(running.backups.clone()),
            maker: Some(maker),
            hour,
            desk: desk.clone(),
            openings: ornis::opening::Desk::default(),
            catalogs: Catalogs::read().expect("the catalogs"),
            seals: Some(SealWishes {
                configuration: Arc::new(world.configuration.clone()),
                record: running.engine.record.clone(),
                randomness: Arc::new(SystemRandomness),
                clock: Arc::new(clock.clone()),
                unwanted: seals.unwanted(),
            }),
            patience: PATIENCE,
            shown: kept.1,
        };
        let behind = Arc::new(behind);
        let clocks = (Arc::new(clock.clone()) as _, Arc::new(clock.clone()) as _);
        let site = Site::new(host, 7443);
        let console = Console::new(site, files, clocks, Arc::new(SystemRandomness)).expect("a document");
        console.put(Some(Arc::new(Reached::Whole(behind.clone()))));
        Self {
            console: Arc::new(console),
            program: follow(&state, (backups, seals), &clock, desk),
            behind,
            provider,
            probe,
            clock,
            world,
            running,
            state,
            log,
        }
    }

    /// End this program and start another one on the same computer.
    pub fn again(self) -> Self {
        Self::of(self.leave())
    }

    /// The program does a task that nothing may follow.
    pub fn meanwhile(&self) {
        self.console.put(Some(Arc::new(self.reached().meanwhile())));
    }

    /// The program as the console asks it.
    pub fn reached(&self) -> Reached {
        Reached::Whole(self.behind.clone())
    }

    /// End this program: what is left is the computer.
    pub fn leave(self) -> World {
        self.world
    }

    /// The browser of `name`, that signs in now with its passkey.
    pub fn enter(&self, name: &str) -> Browser {
        let mut browser = Browser::default();
        self.sign_in(&mut browser, "/sign-in", name);
        browser.token = body(&self.ask(&browser, "/api/1/session"))["token"]
            .as_str()
            .expect("a token")
            .to_owned();
        browser
    }

    /// Go to `path`, sign in as `name` at the provider, and come back: where the console goes on.
    pub fn sign_in(&self, browser: &mut Browser, path: &str, name: &str) -> String {
        let begun = self.console.answer(&browser.asks("GET", path));
        browser.take(&begun);
        let back = self
            .provider
            .sign_in(begun.header("location").expect("the provider"), name);
        let target = back.strip_prefix(ORIGIN).expect("the console").to_owned();
        let page = self.console.answer(&browser.asks("GET", &target));
        assert_eq!(page.status, 200, "{path}");
        browser.take(&page);
        let page = String::from_utf8(page.body().to_vec()).expect("text");
        let address = page.split_once("0;url=").expect("it goes on").1;
        address.split('"').next().unwrap_or_default().to_owned()
    }

    pub fn ask(&self, browser: &Browser, path: &str) -> Answer {
        self.console.answer(&browser.asks("GET", path))
    }

    /// Give an order.
    pub fn give(&self, browser: &Browser, (method, path): (&str, &str), content: Option<Value>) -> Answer {
        let mut asked = browser.asks(method, path);
        if let Some(content) = content {
            set(&mut asked, "content-type", "application/json");
            asked.body = content.to_string().into_bytes();
        }
        self.console.answer(&asked)
    }

    /// The task `task` once it ended.
    pub fn ended(&self, browser: &Browser, task: &str) -> Value {
        for _ in 0..600 {
            let state = body(&self.ask(browser, &format!("/api/1/tasks/{task}")));
            if state["state"] != "running" {
                return state;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the task {task} never ended");
    }

    /// The program found `cause`.
    pub fn found(&self, cause: Cause) {
        let now = self.now();
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .board
            .found(cause, now);
        self.settle();
    }

    /// The program looks at its people, as it does each minute.
    pub fn look_at_people(&self) {
        let people = self.behind.entrance.people().expect("the people").clone();
        let mut watch = PeopleWatch::new(people, Arc::new(self.clock.clone())).without_pause();
        let changes = watch.look();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        changes
            .into_iter()
            .for_each(|change| change.apply(&mut state.board, self.now()));
        drop(state);
        self.settle();
    }

    /// Wait until the console sees the notices as they are now: a look that began before may end without them, the next one has them.
    pub fn settle(&self) {
        let looks = || self.program.looks.load(Ordering::SeqCst);
        let (enough, end) = (looks() + 2, Instant::now() + Duration::from_secs(60));
        while looks() < enough {
            assert!(Instant::now() < end, "the program does not look at its notices");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn now(&self) -> SystemTime {
        self.clock.now()
    }

    /// Take the file `name` of the state folder away.
    pub fn forget(&self, name: &str) {
        let state = &self.world.rotating.computer.state;
        state.remove(&FileName::new(name).expect("a name")).expect("removed");
    }

    /// Put `bytes` in the file `name` of the state folder, as somebody who is not `ornis` does.
    pub fn write(&self, name: &str, bytes: &[u8]) {
        put(&self.world.rotating.computer.state, name, bytes);
    }
}

/// Follow the notices as `ornis run` does, but more often.
fn follow(
    state: &Arc<Mutex<State>>,
    (backups, mut seals): (RunningBackups, RunningSeals),
    clock: &ManualClock,
    desk: Desk,
) -> Program {
    let has_ended = Arc::new(AtomicBool::new(false));
    let looks = Arc::new(AtomicU64::new(0));
    let (state, clock, ended, looked) = (state.clone(), clock.clone(), has_ended.clone(), looks.clone());
    let go_on = move || {
        let zone = Zone::named("America/Bogota").expect("a zone");
        while !ended.load(Ordering::SeqCst) {
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            backups.follow(&mut state, clock.now(), &zone);
            seals.follow(&mut state, clock.now(), &zone);
            desk.follow(&mut state, clock.now());
            drop(state);
            looked.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    Program {
        has_ended,
        looks,
        thread: Some(std::thread::spawn(go_on)),
    }
}

/// Write what the updater leaves of each service, and that every one is ready.
fn host_services(world: &World) {
    let computer = &world.rotating.computer;
    for service in computer.installation.services() {
        let file = computer.installation.layout().hosted(&service.name);
        let made = std::fs::create_dir_all(file.parent().expect("a folder"));
        let hosted = serde_json::to_vec(&service.hosted).expect("JSON");
        made.and_then(|()| std::fs::write(file, hosted)).expect("written");
        if let Some(settings) = &service.hosted.settings {
            let made = std::fs::create_dir_all(settings.file.parent().expect("a folder"));
            let written = br#"{"version":1,"settings":{}}"#;
            made.and_then(|()| std::fs::write(&settings.file, written))
                .expect("written");
        }
        let mark = service.hosted.ready_mark();
        let made = std::fs::create_dir_all(mark.parent().expect("a folder"));
        made.and_then(|()| std::fs::write(mark, b"")).expect("written");
    }
}
