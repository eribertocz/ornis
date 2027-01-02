//! What a person asks of the opening while the program runs.

use super::openings::{NotOpened, Openings};
use crate::identity::Authorized;
use ornis_access::{ConfirmationRequired, ConfirmedAction};
use ornis_random::TaskIdentifier;
use ornis_record::Actor;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Tells how an opening ended.
pub type Tell = Box<dyn FnOnce(&Result<(), NotOpened>) + Send>;

/// An opening that a person asked for.
pub(super) struct Order {
    pub actor: Actor,
    /// The identifier that its person already knows.
    pub task: TaskIdentifier,
    pub tell: Tell,
}

#[derive(Default)]
struct OnDesk {
    order: Option<Order>,
    openings: Option<Openings>,
    last: Option<Result<(), NotOpened>>,
}

/// Where the opening of the program is. Its copies are the same.
#[derive(Clone, Default)]
pub struct Desk(Arc<Mutex<OnDesk>>);

impl Desk {
    fn on_desk(&self) -> MutexGuard<'_, OnDesk> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What says before the order what the checks find; `None` without the office door.
    pub fn openings(&self) -> Option<Openings> {
        self.on_desk().openings.clone()
    }

    /// Ask to open the installation to other devices, for the administrator who confirmed this very action (ACS-3.5): it begins
    /// once the program ended what it does, as the task `task`, and `tell` hears its end.
    pub fn order(&self, authorized: Authorized, task: TaskIdentifier, tell: Tell) -> Result<(), ConfirmationRequired> {
        let actor = authorized.actor_of(ConfirmedAction::OpenToDevices)?;
        let mut on_desk = self.on_desk();
        (on_desk.order, on_desk.last) = (Some(Order { actor, task, tell }), None);
        Ok(())
    }

    /// How the last one of this program ended; `None` while it goes on, and before the first.
    pub fn last(&self) -> Option<Result<(), NotOpened>> {
        self.on_desk().last.clone()
    }

    pub(crate) fn put(&self, openings: Option<Openings>) {
        self.on_desk().openings = openings;
    }

    pub(super) fn end(&self, ended: Result<(), NotOpened>) {
        self.on_desk().last = Some(ended);
    }

    pub(super) fn take_order(&self) -> Option<Order> {
        self.on_desk().order.take()
    }

    /// Whether it is asked for.
    pub(crate) fn is_asked(&self) -> bool {
        self.on_desk().order.is_some()
    }
}
