//! A restore in a thread of its own, from its first step to the last one, while nothing else follows the installation.

use super::assistant::RESTORE_TASK;
use super::desk::{Desk, Order};
use super::doors::RestoreDoors;
use super::restores::{NotRestored, Restores};
use crate::arguments::Folders;
use crate::backup::doors_of;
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

/// The task that a journal has.
#[derive(Deserialize)]
pub(super) struct Left {
    pub assistant: String,
    pub parameters: Parameters,
}

impl Left {
    /// The restore that the last run left in the state folder `disk`. What cannot be read is said by the start.
    pub fn of(disk: &dyn Disk) -> Option<Self> {
        let left: Option<Self> = read_document(disk, &FileName::new(JOURNAL_FILE)?).ok()?;
        left.filter(|left| left.assistant == RESTORE_TASK)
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

/// The restores while nothing else has the state folder.
fn alone(folders: &Folders, parts: &Parts, log: Arc<dyn Log>) -> Result<Option<(Lock, Restores)>, DocumentError> {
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
    Ok(restores_of(folders, parts, &engine)?.map(|restores| (lock, restores)))
}

/// How the drive of a restore ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driven {
    /// Nothing of a restore is left: the start goes on.
    Ended,
    /// The program has to stop: the next one goes on with it, as after a cut.
    Stopped,
}

/// Go on with the restore that the last run left, or do what `order` asks, and wait for the persons that it needs.
pub async fn drive(
    (folders, parts, log): (&Folders, &Parts, Arc<dyn Log>),
    order: Option<Order>,
    mut stop: Pin<&mut impl Future<Output = ()>>,
) -> Result<Driven, StateError> {
    if order.is_none() && Left::of(parts.state.as_ref()).is_none() {
        return Ok(Driven::Ended);
    }
    let restores = alone(folders, parts, log).map_err(|_| StateError::Unusable)?;
    let Some((_lock, restores)) = restores else {
        return Ok(Driven::Ended);
    };
    let desk: &Desk = &parts.restores;
    desk.put(Some(restores.clone()));
    let driving = std::thread::Builder::new()
        .name("restore".to_owned())
        .spawn(move || go_on(&restores, order));
    let driving = driving.map_err(|_| StateError::Unusable)?;
    while !driving.is_finished() {
        if tokio::time::timeout(LOOK, stop.as_mut()).await.is_ok() {
            return Ok(Driven::Stopped);
        }
    }
    Ok(Driven::Ended)
}

/// Do every step, and try again each minute what waits for a disk; the answers of a person go on with it at once.
fn go_on(restores: &Restores, order: Option<Order>) {
    let first = match order {
        Some(order) => restores.restore(restores, order),
        None => restores.settle(),
    };
    let mut is_unsettled = matches!(first, Err(NotRestored::Task(TaskError::Unsettled { .. })));
    let mut tried = Instant::now();
    while restores.goes_on() {
        std::thread::sleep(LOOK);
        if is_unsettled || tried.elapsed() >= ASK_AGAIN {
            let _told = restores.go_on(restores);
            (tried, is_unsettled) = (Instant::now(), false);
        }
    }
}
