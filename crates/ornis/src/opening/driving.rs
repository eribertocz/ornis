//! An opening in a thread of its own, while nothing else follows the installation.

use super::desk::Desk;
use super::openings::{NotOpened, OPENING_TASK, OpeningDoors, Openings};
use crate::arguments::Folders;
use crate::backup::doors_of;
use crate::network::checks::ThisComputer;
use crate::restore::{Driven, Left, alone, in_a_thread};
use crate::run::Parts;
use crate::state::StateError;
use ornis_durable::{DocumentError, Log, SystemDisk};
use ornis_record::Actor;
use ornis_schedule::ASK_AGAIN;
use ornis_task::Engine;
use std::pin::Pin;
use std::sync::Arc;

/// The openings of this computer, over the doors of `parts`; `None` without the office door.
pub(crate) fn openings_of(
    folders: &Folders,
    parts: &Parts,
    engine: &Engine,
) -> Result<Option<Openings>, DocumentError> {
    let backups = doors_of(parts, &engine.disk, &engine.record)?;
    let (Some(backups), Some(network)) = (backups, &parts.network) else {
        return Ok(None);
    };
    Ok(Some(Openings {
        doors: OpeningDoors {
            backups,
            issuing: network.issuing.clone(),
            configuration: Arc::new(SystemDisk::of_a_person(&folders.configuration)),
            computer: Arc::new(ThisComputer),
        },
    }))
}

/// Do the opening that a person asked for, or settle the one that the last run left.
pub(crate) async fn drive(
    (folders, parts, log): (&Folders, &Parts, Arc<dyn Log>),
    stop: Pin<&mut impl Future<Output = ()>>,
) -> Result<Driven, StateError> {
    let order = parts.openings.take_order();
    if order.is_none() && Left::of_task(parts.state.as_ref(), OPENING_TASK).is_none() {
        return Ok(Driven::Ended);
    }
    let desk = parts.openings.clone();
    let Some((_lock, engine)) = alone(parts, log).map_err(|_| StateError::Unusable)? else {
        // Another `ornis` runs: the start says it.
        return Ok(Driven::Ended);
    };
    let openings = openings_of(folders, parts, &engine).map_err(|_| StateError::Unusable)?;
    let Some(openings) = openings else {
        desk.end(Err(NotOpened::Unreadable));
        return Ok(Driven::Ended);
    };
    in_a_thread("opening", move || go_on(&openings, &engine, order, &desk), stop).await
}

/// Do every step, and try again each minute what a fault left, with the services held.
fn go_on(openings: &Openings, engine: &Engine, order: Option<Actor>, desk: &Desk) {
    let mut ended = match order {
        Some(actor) => openings.open(engine, actor),
        None => openings.settle(engine),
    };
    while Left::of_task(engine.disk.as_ref(), OPENING_TASK).is_some() {
        std::thread::sleep(ASK_AGAIN);
        let settled = openings.settle(engine);
        // What a person reads is why it was not opened, once it is known.
        ended = ended.and(settled);
    }
    desk.end(ended);
}
