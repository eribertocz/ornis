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
            roots: Arc::default(),
        }
    }

    fn set(&self) -> MutexGuard<'_, BTreeSet<Fingerprint>> {
        self.roots.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, mut change: impl FnMut(&mut BTreeSet<Fingerprint>)) -> Result<(), TrustError> {
        let is_done = (self.gate)(&mut || change(&mut self.set()));
        is_done.then_some(()).ok_or(TrustError::Failed(ErrorKind::Other))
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
