//! Pausing and resuming an installation of invented modules (PRC-3): what stops and what goes on, a restart, a backup and
//! every interruption meanwhile.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "../../ornis-updater/tests/support/schema.rs"]
mod schema;
#[path = "support/backups.rs"]
mod support;

use ornis::pause::{NotShown, PAUSE_FILE, Pauses, Shown, paused};
use ornis::service_watch::ServiceWatch;
use ornis_durable::{DocumentError, Fault};
use ornis_module::{Hold, Pause, Role, may_start};
use ornis_record::Actor;
use ornis_services::{Phase, ServiceManager, Status, SystemFault};
use ornis_task::{Assistant, Assistants, Engine, Parameters};
use serde_json::{Value, json};
use std::time::Duration;
use support::{DAY, World, every_form, put, read};

fn eva() -> Actor {
    Actor::Person {
        issuer: "https://identity.example".into(),
        subject: "eva".into(),
    }
}

/// `ornis` after a start: what pauses, and the tasks of this version.
struct Running {
    pauses: Pauses,
    engine: Engine,
    backups: ornis::backup::Backups,
}

impl Assistants for Running {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let backup = self.backups.build(identifier, parameters);
        backup.or_else(|| self.pauses.build(identifier, parameters))
    }
}

impl Running {
    fn start(world: &World) -> Self {
        let engine = world.engine();
        let backups = world.backups();
        Self {
            pauses: Pauses {
                doors: backups.doors.clone(),
            },
            engine,
            backups,
        }
    }

    fn pause(&self) -> bool {
        self.pauses.pause(&self.engine, self, eva()).expect("paused")
    }

    fn resume(&self) -> bool {
        self.pauses.resume(&self.engine, self, eva()).expect("resumed")
    }
}

/// The names of the modules that do not run, in the order of their names.
fn stopped(world: &World) -> Vec<String> {
    world.stopped()
}

const MODULES: [&str; 3] = ["ornis-accipiter", "ornis-ceyx", "ornis-nucifraga"];

/// Start the computer again: each service that starts with it looks at the hold and at the pause, as the service host does.
fn restart_the_computer(world: &World) {
    world.manager.start_again();
    let document = |name| read(&world.state, name);
    let hold =
        document("hold.json").map(|bytes| serde_json::from_slice::<Hold>(&bytes).map_err(|_| DocumentError::Format));
    let pause =
        document(PAUSE_FILE).map(|bytes| serde_json::from_slice::<Pause>(&bytes).map_err(|_| DocumentError::Format));
    let (hold, pause) = (hold.transpose(), pause.transpose());
    for service in world
        .manager
        .installed()
        .iter()
        .filter(|service| service.role == Role::Module)
    {
        let name = service.hosted.held_as.as_deref().unwrap_or_default();
        if !may_start(name, &hold, &Ok(None), &pause) {
            let status = Status {
                phase: Phase::Stopped,
                exit: None,
            };
            world.manager.becomes(&service.name, status);
        }
    }
}

/// The actions of the record, each with how it ended.
fn recorded(world: &World) -> Vec<(String, String)> {
    let record = read(&world.state, "record.jsonl").unwrap_or_default();
    let lines = record.split(|byte| *byte == b'\n').filter(|line| !line.is_empty());
    let entries = lines.map(|line| serde_json::from_slice::<Value>(line).expect("an entry"));
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    entries
        .map(|entry| (text(&entry["action"]), text(&entry["target"]["outcome"])))
        .collect()
}

#[test]
fn prc_3_1_case_22_a_pause_stops_every_module_and_not_the_provider_and_resuming_starts_them() {
    let world = every_form("pause");
    let running = Running::start(&world);
    assert_eq!(running.pauses.since(), Ok(None));
    assert!(!running.resume(), "there is nothing to resume");
    assert!(running.pause());
    // The last that starts is the first that stops (PRC-2.4).
    assert_eq!(
        world.done(),
        ["stop ornis-nucifraga", "stop ornis-ceyx", "stop ornis-accipiter"]
    );
    assert_eq!(
        stopped(&world),
        MODULES,
        "the provider goes on, for the sign-in that resumes"
    );
    assert_eq!(world.page.history(), [Some(Shown::Paused)]);
    assert!(running.pauses.since().expect("read").is_some());
    assert!(!running.pause(), "it is paused already");
    assert!(world.done().is_empty());
    assert!(running.resume());
    assert_eq!(
        world.done(),
        ["start ornis-accipiter", "start ornis-ceyx", "start ornis-nucifraga"]
    );
    assert_eq!(world.page.history().last(), Some(&None), "it ended before Ceyx started");
    assert!(stopped(&world).is_empty() && running.pauses.since() == Ok(None));
    let done = |action: &str| (action.to_owned(), "done".to_owned());
    assert_eq!(recorded(&world), [done("paused"), done("resumed")]);
}

#[test]
fn prc_3_2_case_22_1_a_restart_and_the_backup_of_the_night_leave_the_pause_as_it_is() {
    let world = every_form("night");
    assert!(Running::start(&world).pause());
    world.page.history();
    for _ in 0..2 {
        restart_the_computer(&world);
        let running = Running::start(&world);
        assert_eq!(running.engine.recover(&running), Ok(None));
        running.backups.doors.start_paused();
        assert_eq!(stopped(&world), MODULES);
        // No service that the pause stopped gives a notice.
        let services = &running.backups.doors.office.services;
        let down = ServiceWatch::default().look(services, &world.clock, &world.clock);
        assert!(down.is_empty(), "{down:?}");
        world.clock.advance(DAY);
        running.backups.make(&running.engine, Actor::ORNIS).expect("made");
        assert_eq!(stopped(&world), MODULES);
        assert_eq!(world.kept()["paused"], json!([]));
        // Only a module that needs it was started, for its copy, and then the page of the pause came back, without an hour.
        let shown = world.page.history();
        assert_eq!(shown.last(), Some(&Some(Shown::Paused)));
        assert!(shown.iter().flatten().all(|shown| *shown == Shown::Paused), "{shown:?}");
    }
    let running = Running::start(&world);
    assert!(running.resume() && stopped(&world).is_empty());
}

#[test]
fn prc_3_2_a_service_that_a_person_had_stopped_starts_with_the_others_when_ornis_resumes() {
    let world = every_form("stopped-before");
    let accipiter = "ornis-accipiter".to_owned().try_into().expect("a name");
    world.manager.stop(&accipiter).expect("stopped");
    let running = Running::start(&world);
    assert!(running.pause() && running.resume());
    assert!(stopped(&world).is_empty());
}

#[test]
fn adm_3_1_and_net_4_4_case_7_while_a_task_has_ceyx_stopped_its_page_says_until_when() {
    let world = every_form("maintenance");
    let running = Running::start(&world);
    let before = world.clock.clone();
    running.backups.make(&running.engine, Actor::ORNIS).expect("made");
    let shown = world.page.history();
    let until = ornis_clock::Clock::now(&before) + Duration::from_secs(30 * 60);
    assert!(shown.contains(&Some(Shown::Maintenance { until })), "{shown:?}");
    assert_eq!(shown.last(), Some(&None));
    assert!(stopped(&world).is_empty());
}

#[test]
fn net_4_4_a_page_that_fails_stops_neither_a_backup_nor_a_pause() {
    let world = every_form("page-fails");
    world.page.fail(Some(NotShown::Busy));
    let running = Running::start(&world);
    running.backups.make(&running.engine, Actor::ORNIS).expect("made");
    assert!(stopped(&world).is_empty());
    assert!(running.pause());
    assert_eq!(stopped(&world), MODULES);
    // It is tried again at each look.
    world.page.fail(None);
    running.backups.doors.start_paused();
    assert_eq!(world.page.history(), [Some(Shown::Paused)]);
}

/// Whether the installation is wholly paused, after `ornis` started again on a computer that works; one that is neither
/// paused nor running fails the test.
fn is_paused(world: &World, context: &str) -> bool {
    world.power.start_again();
    world.state.start_again();
    world.state.make_room();
    restart_the_computer(world);
    let running = Running::start(world);
    running.engine.recover(&running).expect("recovered");
    running.backups.doors.start_paused();
    for name in ["hold.json", "task.json"] {
        assert!(read(&world.state, name).is_none(), "{context}: {name}");
    }
    assert_eq!(world.kept()["paused"], json!([]), "{context}");
    let is_paused = running.pauses.since().expect("read").is_some();
    let expected: &[&str] = if is_paused { &MODULES } else { &[] };
    assert_eq!(stopped(world), expected, "{context}");
    let page = world.page.history().last().copied().flatten();
    assert_eq!(page, is_paused.then_some(Shown::Paused), "{context}");
    is_paused
}

/// What breaks one call, and its name.
type Break = (&'static str, fn(&World, usize));

const BREAKS: [Break; 9] = [
    ("cut nothing", |world, call| {
        world.state.fault_at(call, Fault::CutAfter(0))
    }),
    ("cut part", |world, call| {
        world.state.fault_at(call, Fault::CutAfter(10))
    }),
    ("cut whole", |world, call| {
        world.state.fault_at(call, Fault::CutAfter(usize::MAX))
    }),
    ("fail", |world, call| world.state.fault_at(call, Fault::Fail)),
    ("fill", |world, call| world.state.fault_at(call, Fault::FillAfter(10))),
    ("service fails", |world, call| {
        world.power.fault_at(call, SystemFault::Fail)
    }),
    ("service fails after", |world, call| {
        world.power.fault_at(call, SystemFault::FailAfter)
    }),
    ("cut before", |world, call| {
        world.power.fault_at(call, SystemFault::CutBefore)
    }),
    ("cut after", |world, call| {
        world.power.fault_at(call, SystemFault::CutAfter)
    }),
];

/// Break each call in turn, of a pause or of its end, with the break `name`.
fn break_every_call((name, breaks): Break, resumes: bool) {
    let mut seen = [0, 0];
    let folder = format!("broken-{}-{resumes}", name.replace(' ', "-"));
    for call in 0.. {
        let world = every_form(&folder);
        if resumes {
            assert!(Running::start(&world).pause());
        }
        breaks(&world, call);
        let running = Running::start(&world);
        let done = if resumes {
            running.pauses.resume(&running.engine, &running, eva())
        } else {
            running.pauses.pause(&running.engine, &running, eva())
        };
        let context = format!("{name}, resumes {resumes}, call {call}: {done:?}");
        let is_paused = is_paused(&world, &context);
        seen[usize::from(is_paused)] += 1;
        if done == Ok(true) {
            assert_eq!(is_paused, !resumes, "{context}");
            // Past the last call nothing breaks any more.
            if call > 60 {
                break;
            }
        }
    }
    let is_a_failure = name == "fail" || name == "fill";
    assert!(!is_a_failure || seen.iter().all(|count| *count > 0), "{name} {seen:?}");
}

#[test]
fn arc_2_3_case_5_and_arc_4_4_a_pause_and_its_end_broken_anywhere_are_done_or_undone() {
    std::thread::scope(|scope| {
        for of_one in BREAKS {
            for resumes in [false, true] {
                scope.spawn(move || break_every_call(of_one, resumes));
            }
        }
    });
}

#[test]
fn arc_2_5_and_prc_7_6_the_file_of_a_pause_is_a_contract_and_a_damaged_one_is_unknown() {
    let schema: Value = serde_json::from_str(include_str!("../contract/pause-1.schema.json")).expect("JSON");
    let example: Value = serde_json::from_str(include_str!("../contract/examples/pause-1.json")).expect("JSON");
    assert!(schema::is_valid(&schema, &example));
    let world = every_form("contract");
    assert!(Running::start(&world).pause());
    let written = read(&world.state, PAUSE_FILE).expect("a file");
    let document: Value = serde_json::from_slice(&written).expect("JSON");
    assert!(schema::is_valid(&schema, &document));
    // Nothing says who it was: every service may read it.
    assert!(!String::from_utf8_lossy(&written).contains("eva"));
    put(&world.state, PAUSE_FILE, example.to_string().as_bytes());
    let known = paused(&world.state).expect("read").expect("a pause");
    assert!(known.services.contains("ceyx"));
    for damaged in [
        &written[..10],
        b"{}",
        b"{\"version\":2,\"since\":\"2026-12-26T07:30:00.000Z\",\"services\":[]}",
    ] {
        put(&world.state, PAUSE_FILE, damaged);
        assert_eq!(paused(&world.state), Err(DocumentError::Format));
        let running = Running::start(&world);
        assert!(running.pauses.resume(&running.engine, &running, eva()).is_err());
        assert_eq!(
            read(&world.state, PAUSE_FILE).as_deref(),
            Some(damaged),
            "it stays as it is"
        );
    }
}
