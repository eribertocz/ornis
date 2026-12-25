//! A store in memory, for tests.

use crate::store::{Fingerprint, Kept, Root, TrustError, TrustStore};
use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What does each change of the simulated system, or fails before or after it, as a cut of the power does
/// (ARC-4.4). It gives whether the change says that it was done.
pub type Gate = Arc<dyn Fn(&mut dyn FnMut()) -> bool + Send + Sync>;

/// A store in memory. Its copies are the same.
#[derive(Clone)]
pub struct SimulatedTrust {
    gate: Gate,
    /// What the store is made from, which no program reads.
    files: Arc<Mutex<BTreeSet<Fingerprint>>>,
    roots: Arc<Mutex<BTreeSet<Fingerprint>>>,
}

impl Default for SimulatedTrust {
    fn default() -> Self {
        Self::new(Arc::new(|change| {
            change();
            true
        }))
    }
}

impl SimulatedTrust {
    /// A store without roots, whose changes go through `gate`.
    pub fn new(gate: Gate) -> Self {
        Self {
            gate,
            files: Arc::default(),
            roots: Arc::default(),
        }
    }

    fn set(&self) -> MutexGuard<'_, BTreeSet<Fingerprint>> {
        self.roots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Change the files, and then the store: two changes, as those of Linux, with a cut between them.
    fn change(&self, change: impl Fn(&mut BTreeSet<Fingerprint>)) -> Result<(), TrustError> {
        for place in [&self.files, &self.roots] {
            let is_done = (self.gate)(&mut || change(&mut place.lock().unwrap_or_else(PoisonError::into_inner)));
            is_done.then_some(()).ok_or(TrustError::Failed(ErrorKind::Other))?;
        }
        Ok(())
    }

    /// Let somebody else trust the root `der`.
    pub fn have(&self, der: &[u8]) {
        self.set().insert(Fingerprint::of(der));
    }

    /// The fingerprints of the roots, in order.
    pub fn roots(&self) -> Vec<Fingerprint> {
        self.set().iter().cloned().collect()
    }
}

impl TrustStore for SimulatedTrust {
    fn plan(&self, root: Root<'_>) -> Result<Vec<Kept>, TrustError> {
        let fingerprint = root.fingerprint();
        let is_there = self.set().contains(&fingerprint);
        Ok(if is_there {
            Vec::new()
        } else {
            vec![Kept::Store { fingerprint }]
        })
    }

    fn trust(&self, root: Root<'_>, _plan: &[Kept]) -> Result<(), TrustError> {
        self.change(|roots| {
            roots.insert(root.fingerprint());
        })
    }

    fn is_trusted(&self, recorded: &[Kept]) -> Result<bool, TrustError> {
        let roots = self.set();
        let is_there = |kept: &Kept| matches!(kept, Kept::Store { fingerprint } if roots.contains(fingerprint));
        Ok(!recorded.is_empty() && recorded.iter().all(is_there))
    }

    fn forget(&self, recorded: &[Kept]) -> Result<(), TrustError> {
        for kept in recorded {
            if let Kept::Store { fingerprint } = kept {
                self.change(|roots| {
                    roots.remove(fingerprint);
                })?;
            }
        }
        Ok(())
    }
}
