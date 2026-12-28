//! One count of every call that `ornis` makes to every door, so that a test breaks each of them once (ARC-4.4).
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_durable::{Disk, DiskError, FileName, Lock, SimulatedDisk, Sync};
use std::io::{ErrorKind, Read};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What happens at the chosen call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It fails and does nothing.
    Before,
    /// It is done, and its answer never comes.
    After,
    /// The power is cut before it: nothing works until the computer starts again.
    CutBefore,
    /// The power is cut after it.
    CutAfter,
}

impl Broken {
    pub const ALL: [Self; 4] = [Self::Before, Self::After, Self::CutBefore, Self::CutAfter];

    pub const fn is_cut(self) -> bool {
        matches!(self, Self::CutBefore | Self::CutAfter)
    }
}

#[derive(Default)]
struct State {
    calls: usize,
    fault: Option<(usize, Broken)>,
    is_off: bool,
}

/// The count, whose copies are the same.
#[derive(Clone, Default)]
pub struct Faults(Arc<Mutex<State>>);

impl Faults {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Meet `fault` at the call number `call` from now, the next one being 0.
    pub fn at(&self, call: usize, fault: Broken) {
        let mut state = self.state();
        state.fault = Some((state.calls + call, fault));
    }

    pub fn calls(&self) -> usize {
        self.state().calls
    }

    /// The computer starts again.
    pub fn start_again(&self) {
        let mut state = self.state();
        (state.is_off, state.fault) = (false, None);
    }

    /// One call: `done` is what it does, and `broken` what whoever asked sees when it fails.
    pub fn call<T>(&self, broken: impl FnOnce() -> T, done: impl FnOnce() -> T) -> T {
        let fault = {
            let mut state = self.state();
            if state.is_off {
                return broken();
            }
            let call = state.calls;
            state.calls += 1;
            let fault = state.fault.filter(|(at, _)| *at == call).map(|(_, fault)| fault);
            state.is_off = fault.is_some_and(Broken::is_cut);
            fault
        };
        match fault {
            None => done(),
            Some(Broken::Before | Broken::CutBefore) => broken(),
            Some(Broken::After | Broken::CutAfter) => {
                let _nobody_hears_it = done();
                broken()
            }
        }
    }

    pub fn is_off(&self) -> bool {
        self.state().is_off
    }
}

/// A folder whose changes are counted.
#[derive(Clone)]
pub struct CountedDisk {
    pub disk: SimulatedDisk,
    pub faults: Faults,
}

const NO_ANSWER: DiskError = DiskError::Failed(ErrorKind::Other);

impl CountedDisk {
    fn change<T>(&self, done: impl FnOnce(&SimulatedDisk) -> Result<T, DiskError>) -> Result<T, DiskError> {
        self.faults.call(|| Err(NO_ANSWER), || done(&self.disk))
    }

    fn look<T>(&self, done: impl FnOnce(&SimulatedDisk) -> Result<T, DiskError>) -> Result<T, DiskError> {
        if self.faults.is_off() {
            Err(NO_ANSWER)
        } else {
            done(&self.disk)
        }
    }
}

impl Disk for CountedDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        self.look(|disk| disk.reader(name))
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        self.change(|disk| disk.write(name, bytes))
    }

    fn append(&self, name: &FileName, bytes: &[u8], sync: Sync) -> Result<(), DiskError> {
        self.change(|disk| disk.append(name, bytes, sync))
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.change(|disk| disk.truncate(name, length))
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.change(|disk| disk.rename(from, to))
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.change(|disk| disk.remove(name))
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        self.look(Disk::files)
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        self.look(Disk::is_empty)
    }

    fn keep_private(&self, files: &[FileName]) -> Result<(), DiskError> {
        self.look(|disk| disk.keep_private(files))
    }

    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        self.look(|disk| disk.lock(name))
    }
}
