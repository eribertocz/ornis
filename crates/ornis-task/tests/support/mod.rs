//! An invented assistant whose steps create files, and an engine to run it.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_clock::{Clock, FixedClock};
use ornis_durable::{Disk, FileName, MemoryLog, Sync};
use ornis_random::SystemRandomness;
use ornis_record::{Action, Entry, Outcome, Record, Target, TargetMember};
use ornis_task::{Assistant, Assistants, Context, Engine, Failure, Parameters, ServiceName, Step, Waiting};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const STEPS: [&str; 3] = ["one", "two", "three"];

pub fn file(name: &str) -> FileName {
    FileName::new(name).expect("a file name")
}

pub fn clock() -> FixedClock {
    FixedClock::at_unix_seconds(1_800_000_000)
}

pub fn error() -> Failure {
    Failure::Error(ErrorMessage::new(ErrorKey::CONFIGURATION_UNREADABLE, None))
}

/// What a test makes a step do besides its work.
pub type Extra = Arc<dyn Fn(&str, &str, &Context<'_>) -> Result<(), Failure> + Send + std::marker::Sync>;

/// A step that creates the file of its name; undone, the file is absent.
struct CreateFile {
    name: &'static str,
    disk: Arc<dyn Disk>,
    /// Whether it touches a service.
    touches: bool,
    /// Whether the services are given back when it begins.
    gives_back: bool,
    /// Whether the task is not undone any more once it began.
    is_only_finished: bool,
    did_nothing: bool,
    /// Whether it says that a person has not answered yet.
    waits: Arc<AtomicBool>,
    /// What it leaves in the journal once it is done.
    learned: Parameters,
    extra: Extra,
}

impl Step for CreateFile {
    fn identifier(&self) -> &'static str {
        self.name
    }

    fn services(&self) -> Vec<ServiceName> {
        let service = self
            .touches
            .then(|| ServiceName::new(&format!("service-{}", self.name)));
        service.flatten().into_iter().collect()
    }

    fn gives_services_back(&self) -> bool {
        self.gives_back
    }

    fn is_only_finished(&self) -> bool {
        self.is_only_finished
    }

    fn did_nothing(&self, _: &Context<'_>) -> bool {
        self.did_nothing
    }

    fn waits_for_a_person(&self, _: &Context<'_>) -> bool {
        self.waits.load(Ordering::SeqCst)
    }

    fn check(&self, context: &Context<'_>) -> Vec<Failure> {
        (self.extra)(self.name, "check", context).err().into_iter().collect()
    }

    fn apply(&self, context: &Context<'_>) -> Result<(), Failure> {
        self.disk.write(&file(self.name), b"half")?;
        (self.extra)(self.name, "apply", context)?;
        Ok(self.disk.write(&file(self.name), b"whole")?)
    }

    fn verify(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.extra)(self.name, "verify", context)?;
        let whole = self.disk.read(&file(self.name))? == Some(b"whole".to_vec());
        whole.then_some(()).ok_or_else(error)
    }

    fn learned(&self) -> Parameters {
        self.learned.clone()
    }

    fn undo(&self, context: &Context<'_>) -> Result<(), Failure> {
        (self.extra)(self.name, "undo", context)?;
        Ok(self.disk.remove(&file(self.name))?)
    }
}

/// One installation with its engine.
pub struct World {
    pub disk: Arc<dyn Disk>,
    /// Where the steps work: the state folder, unless a test gives another.
    pub work: Arc<dyn Disk>,
    pub log: MemoryLog,
    pub engine: Engine,
    pub finish_from: usize,
    /// The position of the first step that touches a service.
    pub touches_from: usize,
    /// The step that gives the services back, after which none is touched.
    pub gives_back: Option<&'static str>,
    /// The position of the first step that can only be finished.
    pub only_finished_from: usize,
    /// Whether such a step says that it did nothing.
    pub did_nothing: bool,
    /// The step that waits while a person has not answered, and whether that is so.
    pub waits: (&'static str, Arc<AtomicBool>),
    /// What the first step leaves in the journal once it is done.
    pub learned: Parameters,
    pub extra: Extra,
}

impl World {
    /// The program started on the folder `disk`.
    pub fn start(disk: Arc<dyn Disk>, finish_from: usize) -> Self {
        let (record, examination) = Record::open(disk.clone()).expect("the record opens");
        assert_eq!(examination.altered, None);
        let log = MemoryLog::default();
        let engine = Engine {
            disk: disk.clone(),
            clock: Arc::new(clock()),
            randomness: Arc::new(SystemRandomness),
            log: Arc::new(log.clone()),
            record: Arc::new(Mutex::new(record)),
            waiting: Waiting::default(),
        };
        Self {
            work: disk.clone(),
            disk,
            log,
            engine,
            finish_from,
            touches_from: 1,
            gives_back: None,
            only_finished_from: STEPS.len(),
            did_nothing: false,
            waits: ("two", Arc::default()),
            learned: Parameters::new(),
            extra: Arc::new(|_, _, _| Ok(())),
        }
    }

    /// The same world with steps that also do `extra`.
    pub fn with(
        mut self,
        extra: impl Fn(&str, &str, &Context<'_>) -> Result<(), Failure> + Send + std::marker::Sync + 'static,
    ) -> Self {
        self.extra = Arc::new(extra);
        self
    }

    /// The same world with steps that work on `work`.
    pub fn working_on(mut self, work: Arc<dyn Disk>) -> Self {
        self.work = work;
        self
    }

    /// The same world with a service in every step, the first one included.
    pub fn touching_all(mut self) -> Self {
        self.touches_from = 0;
        self
    }

    pub fn assistant(&self) -> Assistant {
        let touches = |name| STEPS.iter().skip(self.touches_from).any(|step| *step == name);
        let step = |name| {
            Box::new(CreateFile {
                name,
                touches: touches(name) && (self.gives_back.is_none() || name == "one"),
                gives_back: self.gives_back == Some(name),
                is_only_finished: STEPS.iter().skip(self.only_finished_from).any(|step| *step == name),
                did_nothing: self.did_nothing,
                waits: if self.waits.0 == name {
                    self.waits.1.clone()
                } else {
                    Arc::default()
                },
                learned: if name == "one" {
                    self.learned.clone()
                } else {
                    Parameters::new()
                },
                disk: self.work.clone(),
                extra: self.extra.clone(),
            }) as Box<dyn Step>
        };
        Assistant {
            identifier: "invented",
            parameters: Parameters::from([("copy".into(), "copy-1".into())]),
            action: Action::Backup,
            target: Target::new().with(TargetMember::Item, "copy-1"),
            steps: STEPS.map(step).into(),
            room: Vec::new(),
            expected: Duration::from_secs(600),
            finish_from: self.finish_from,
        }
    }

    /// Whether every step is done, or none; anything else fails the test.
    pub fn is_done(&self) -> bool {
        let done = STEPS.map(|name| self.work.read(&file(name)).expect("readable"));
        if done.iter().all(|content| content.as_deref() == Some(b"whole")) {
            return true;
        }
        assert!(done.iter().all(Option::is_none), "a mix: {done:?}");
        false
    }

    pub fn exists(&self, name: &str) -> bool {
        self.disk.read(&file(name)).expect("readable").is_some()
    }

    /// The entries of the record: the action and the outcome of each.
    pub fn recorded(&self) -> Vec<(Action, String)> {
        let outcome = |entry: &Entry| entry.target.known.outcome().map_or("", Outcome::as_str).to_owned();
        let entries = self.entries();
        entries
            .iter()
            .map(|entry| (entry.action.known().expect("known"), outcome(entry)))
            .collect()
    }

    pub fn entries(&self) -> Vec<Entry> {
        let record = self.engine.record.lock().expect("no panic");
        record.read(1, 100).expect("readable")
    }
}

impl Assistants for World {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        let assistant = self.assistant();
        let mut known = assistant.parameters.clone();
        known.extend(self.learned.clone());
        (identifier == "invented" && [&assistant.parameters, &known].contains(&parameters)).then_some(assistant)
    }
}

/// The time of the clock of every world.
pub fn now() -> std::time::SystemTime {
    clock().now()
}

/// Write a file of the state folder by hand.
pub fn write(disk: &dyn Disk, name: &str, content: &str) {
    disk.append(&file(name), content.as_bytes(), Sync::Durable)
        .expect("written");
}
