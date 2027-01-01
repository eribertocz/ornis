//! What a person asks of the restore while the program runs: the program ends what follows the installation, restores, and
//! reads everything again.

use super::file::{Found, NotRead, Typed};
use super::restores::{Allowed, NotRestored, Restored, Restores};
use ornis_random::TaskIdentifier;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Tells how a restore ended.
pub type Tell = Box<dyn FnOnce(&Result<Restored, NotRestored>) + Send>;

/// Who hears of a restore that the console asked for: its task, whose identifier a person already knows, and its end.
pub struct Told {
    pub(super) task: TaskIdentifier,
    tell: Option<Tell>,
}

impl Told {
    /// The restore is the task `task`, and `tell` hears its end once, whatever becomes of it.
    pub fn new(task: TaskIdentifier, tell: Tell) -> Self {
        Self { task, tell: Some(tell) }
    }

    /// It ended so.
    pub(crate) fn end(mut self, ended: &Result<Restored, NotRestored>) {
        if let Some(tell) = self.tell.take() {
            tell(ended);
        }
    }
}

impl Drop for Told {
    /// One that never began changed nothing.
    fn drop(&mut self) {
        if let Some(tell) = self.tell.take() {
            tell(&Err(NotRestored::File(NotRead::Absent)));
        }
    }
}

/// A restore that a person asks for.
pub struct Order {
    /// Who hears of it.
    pub told: Option<Told>,
    /// Who.
    pub allowed: Allowed,
    /// The file, as [`Restores::look`] found it.
    pub found: Found,
    /// What was typed of its sheet, which the restore reads once.
    pub typed: Option<Typed>,
    /// The parts of now that the archive goes without, once a restore stopped because nobody can read them (BKP-5.13).
    pub without: Vec<String>,
}

#[derive(Default)]
struct OnDesk {
    order: Option<Order>,
    restores: Option<Restores>,
}

/// Where the restores of the program are. Its copies are the same.
#[derive(Clone, Default)]
pub struct Desk(Arc<Mutex<OnDesk>>);

impl Desk {
    fn on_desk(&self) -> MutexGuard<'_, OnDesk> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What reads a file, answers what a restore waits for, and says how the last one ended; `None` without the office door.
    pub fn restores(&self) -> Option<Restores> {
        self.on_desk().restores.clone()
    }

    /// From now on these are the ones of the program.
    pub fn put(&self, restores: Option<Restores>) {
        let mut on_desk = self.on_desk();
        let mut restores = restores;
        if let (Some(restores), Some(earlier)) = (&mut restores, &on_desk.restores) {
            restores.follow(earlier);
        }
        on_desk.restores = restores;
    }

    /// Let `restores` do `order`, as the task that who ordered it already knows: the same, with what was remembered until now.
    pub fn take_up(&self, restores: Restores, order: Option<&Order>) -> Restores {
        let restores = restores.for_order(order);
        self.put(Some(restores.clone()));
        self.restores().unwrap_or(restores)
    }

    /// Ask for a restore: it begins once the program ended what it does.
    pub fn order(&self, order: Order) {
        self.on_desk().order = Some(order);
    }

    /// What was asked for, once.
    pub fn take_order(&self) -> Option<Order> {
        self.on_desk().order.take()
    }

    /// Whether a restore is asked for.
    pub(crate) fn is_asked(&self) -> bool {
        self.on_desk().order.is_some()
    }
}
