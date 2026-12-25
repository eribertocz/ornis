//! Which services were told that they have a new certificate (DLV-6.6). It is written before the certificate takes its
//! place, so a program that ends before the service knows it tells it again at its next start.

use crate::domain::orders::{Entry, Orders};
use ornis_clock::{Lifetime, Monotonic};
use ornis_durable::Disk;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// The rest of `ornis` looks every minute at what this one tells: after so long it did what it had to do, or never will.
const SURELY_TOLD: Duration = Duration::from_secs(5 * 60);

/// Those that this program told since it started.
pub struct Told {
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    names: BTreeMap<String, Lifetime>,
}

impl Told {
    /// None yet, by the clock `monotonic`.
    pub fn new(monotonic: Arc<dyn Monotonic + Send + Sync>) -> Self {
        Self {
            monotonic,
            names: BTreeMap::new(),
        }
    }

    /// `name` is told now.
    pub fn tell(&mut self, name: &str) {
        let surely = Lifetime::starting_now(self.monotonic.as_ref(), SURELY_TOLD);
        self.names.insert(name.to_owned(), surely);
    }

    /// Whether `name` has to be told, because the program that did it may have ended; one that was surely told is so no
    /// more in its `entry`.
    pub fn is_to_tell(&mut self, name: &str, entry: &mut Entry) -> bool {
        if !entry.is_new {
            return false;
        }
        let Some(told) = self.names.get(name) else { return true };
        if told.remaining(self.monotonic.as_ref()).is_none() {
            (entry.is_new, entry.replaced) = (false, None);
            self.names.remove(name);
        }
        false
    }
}

/// The same for the certificate of a company, with the state folder that keeps it.
pub struct ToldOfCompany {
    told: Told,
    orders: Orders,
    /// What the disk has of them.
    kept: Orders,
    state: Arc<dyn Disk>,
}

impl ToldOfCompany {
    /// What `orders`, which the folder `state` has, say.
    pub fn new(state: Arc<dyn Disk>, orders: Orders, monotonic: Arc<dyn Monotonic + Send + Sync>) -> Self {
        Self {
            told: Told::new(monotonic),
            kept: orders.clone(),
            orders,
            state,
        }
    }

    fn keep(&mut self) {
        // On a full disk the service has its certificate all the same, and a cut may leave it untold.
        let _kept = self.orders.keep_changes(&mut self.kept, self.state.as_ref());
    }

    /// The service `name` is about to have a new certificate, after one that ends at `replaced`, and is told.
    pub fn begin(&mut self, name: &str, replaced: Option<SystemTime>) {
        let entry = self.orders.of_mut(name);
        entry.replaces(replaced);
        entry.is_new = true;
        self.keep();
        self.told.tell(name);
    }

    /// Whether `name` has to be told now, because the program that did it may have ended: the end of the certificate that
    /// its service may still show, when it had one.
    pub fn to_tell(&mut self, name: &str) -> Option<Option<SystemTime>> {
        let is_to_tell = self.told.is_to_tell(name, self.orders.of_mut(name));
        if is_to_tell {
            self.told.tell(name);
        }
        self.keep();
        is_to_tell.then(|| self.orders.of(name).replaced)
    }
}
