//! A restore in a thread of its own, from its first step to the last one, while nothing else follows the installation.

use super::assistant::RESTORE_TASK;
use super::desk::{Desk, Order};
use super::doors::RestoreDoors;
use super::restores::{NotRestored, Restores};
use crate::arguments::Folders;
use crate::backup::doors_of;
use crate::console::engine_of;
use crate::identity::{Opened, Places};
use crate::run::Parts;
use crate::seals::copies_of;
use crate::state::{RUN_LOCK_FILE, StateError};
use ornis_durable::{Disk, DiskError, DocumentError, FileName, Lock, Log, SystemDisk, read_document};
use ornis_record::Record;
use ornis_schedule::ASK_AGAIN;
use ornis_task::{Engine, JOURNAL_FILE, Parameters, TaskError, Waiting};
use serde::Deserialize;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the thread looks whether a person answered.
const LOOK: Duration = Duration::from_millis(500);

/// How often it looks whether the administrator that a person created has its passkey.
const SOON: Duration = Duration::from_secs(5);

/// The task that a journal has.
#[derive(Deserialize)]
pub(crate) struct Left {
    pub assistant: String,
    pub parameters: Parameters,
}

impl Left {
    /// The restore that the last run left in the state folder `disk`. What cannot be read is said by the start.
    pub fn of(disk: &dyn Disk) -> Option<Self> {
        Self::of_task(disk, RESTORE_TASK)
    }

    /// The same for the task `identifier`.
    pub fn of_task(disk: &dyn Disk, identifier: &str) -> Option<Self> {
        let left: Option<Self> = read_document(disk, &FileName::new(JOURNAL_FILE)?).ok()?;
        left.filter(|left| left.assistant == identifier)
    }
}

/// The restores of this computer, over the doors of `parts`, whose tasks `engine` runs; `None` without the office door.
pub fn restores_of(folders: &Folders, parts: &Parts, engine: &Engine) -> Result<Option<Restores>, DocumentError> {
    let (state, record) = (engine.disk.clone(), engine.record.clone());
    let backups = doors_of(parts, &state, &record)?;
    let (Some(backups), Some(office), Some(network)) = (backups, parts.office.clone(), &parts.network) else {
        return Ok(None);
    };
    let issuing = network.issuing.clone();
    let (of_people, helper) = (state.clone(), issuing.clone());
    let (clock, monotonic, randomness) = (parts.clock.clone(), parts.monotonic.clone(), parts.randomness.clone());
    let copies = copies_of(parts, &state, &record);
    let doors = RestoreDoors {
        backups,
        issuing,
        configuration: Arc::new(SystemDisk::of_a_person(&folders.configuration)),
        state,
        reopen: Arc::new(move |configuration, engine| {
            let places = Places {
                configuration: configuration.clone(),
                office: office.clone(),
                issuing: helper.clone(),
                clock: clock.clone(),
                monotonic: monotonic.clone(),
                randomness: randomness.clone(),
                state: of_people.clone(),
            };
            Opened::open(Some(places)).ok()?.for_a_restore(engine).ok()?
        }),
        copy_outside: Arc::new(move |configuration| {
            if let Some(copies) = copies(configuration) {
                // Without an answer it is tried again when the program follows it.
                let _tried_again = copies.copy();
            }
        }),
    };
    Ok(Some(Restores::new(doors, engine.clone())))
}

/// The engine of a task that nothing else of `ornis` may follow, while no other program has the state folder.
pub(crate) fn alone(parts: &Parts, log: Arc<dyn Log>) -> Result<Option<(Lock, Engine)>, DocumentError> {
    let file = FileName::new(RUN_LOCK_FILE).ok_or(DiskError::Refused)?;
    let Some(lock) = parts.state.lock(&file)? else {
        // Another `ornis` runs: the start says it.
        return Ok(None);
    };
    // An altered record is told by the start that follows.
    let (record, _) = Record::open(parts.state.clone()).map_err(|error| error.0)?;
    let engine = Engine {
        disk: parts.state.clone(),
        clock: parts.clock.clone(),
        randomness: parts.randomness.clone(),
        log,
        record: Arc::new(Mutex::new(record)),
        waiting: Waiting::default(),
    };
    Ok(Some((lock, engine)))
}

/// Do `work` in a thread called `name`, and wait for it unless `stop` ends before.
pub(crate) async fn in_a_thread(
    name: &str,
    work: impl FnOnce() + Send + 'static,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> Result<Driven, StateError> {
    let driving = std::thread::Builder::new().name(name.to_owned()).spawn(work);
    let driving = driving.map_err(|_| StateError::Unusable)?;
    while !driving.is_finished() {
        if tokio::time::timeout(LOOK, stop.as_mut()).await.is_ok() {
            return Ok(Driven::Stopped);
        }
    }
    Ok(Driven::Ended)
}

/// How the drive of a restore, or of another task that nothing follows, ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driven {
    /// Nothing of it is left: the start goes on.
    Ended,
    /// The program has to stop: the next one goes on with it, as after a cut.
    Stopped,
}

/// Go on with the restore that the last run left, or do what `order` asks, and wait for the persons that it needs.
pub async fn drive(
    (folders, parts, log): (&Folders, &Parts, Arc<dyn Log>),
    order: Option<Order>,
    stop: Pin<&mut impl Future<Output = ()>>,
) -> Result<Driven, StateError> {
    if order.is_none() && Left::of(parts.state.as_ref()).is_none() {
        return Ok(Driven::Ended);
    }
    let Some((_lock, engine)) = alone(parts, log).map_err(|_| StateError::Unusable)? else {
        return Ok(Driven::Ended);
    };
    let restores = restores_of(folders, parts, &engine).map_err(|_| StateError::Unusable)?;
    let Some(restores) = restores else {
        return Ok(Driven::Ended);
    };
    let desk: &Desk = &parts.restores;
    let restores = desk.take_up(restores, order.as_ref());
    in_a_thread("restore", move || restores.drive(order), stop).await
}

impl Restores {
    /// These, whose next task is the one that who ordered it already knows.
    #[must_use]
    pub fn for_order(&self, order: Option<&Order>) -> Self {
        let told = order.and_then(|order| order.told.as_ref());
        let mut own = self.clone();
        if let Some(told) = told {
            own.engine = engine_of(&own.engine, told.task);
        }
        own
    }

    /// Do every step, and try again each minute what waits for a disk; the answers of a person go on with it at once.
    pub fn drive(&self, mut order: Option<Order>) {
        let told = order.as_mut().and_then(|order| order.told.take());
        let first = match order {
            Some(order) => self.restore(self, order),
            None => self.settle(),
        };
        let mut is_unsettled = matches!(first, Err(NotRestored::Task(TaskError::Unsettled { .. })));
        let mut tried = Instant::now();
        while self.goes_on() {
            std::thread::sleep(LOOK);
            // The passkey of an administrator that was just created comes without an answer of anybody.
            let wait = if self.is_registering() { SOON } else { ASK_AGAIN };
            if is_unsettled || self.was_answered() || tried.elapsed() >= wait {
                let _told = self.go_on(self);
                (tried, is_unsettled) = (Instant::now(), false);
            }
        }
        if let Some(told) = told {
            told.end(&self.last().unwrap_or(first));
        }
    }
}
