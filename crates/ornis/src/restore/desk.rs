//! What a person asks of the restore while the program runs: the program ends what follows the installation, restores, and
//! reads everything again.

use super::file::{Found, Typed};
use super::restores::{Allowed, Restores};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How often the program looks whether something was asked.
const LOOK: Duration = Duration::from_millis(500);

/// A restore that a person asks for.
pub struct Order {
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

    pub(crate) fn put(&self, restores: Option<Restores>) {
        let mut on_desk = self.on_desk();
        let mut restores = restores;
        if let (Some(restores), Some(earlier)) = (&mut restores, &on_desk.restores) {
            restores.follow(earlier);
        }
        on_desk.restores = restores;
    }

    /// Ask for a restore: it begins once the program ended what it does.
    pub fn order(&self, order: Order) {
        self.on_desk().order = Some(order);
    }

    pub(crate) fn take_order(&self) -> Option<Order> {
        self.on_desk().order.take()
    }

    /// Wait until a restore is asked for.
    pub(crate) async fn is_asked(&self) {
        while self.on_desk().order.is_none() {
            tokio::time::sleep(LOOK).await;
        }
    }
}
