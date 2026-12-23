//! A disk in memory, for tests, that fails at a chosen call (ARC-4.4).

use crate::disk::{Disk, DiskError, FileName, Lock, Sync};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, ErrorKind, Read};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// What happens at the chosen call. A call that writes bytes may stop after some of them; a
/// rename, a deletion or a cut of a file is done when at least one byte is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// This call alone fails, and changes nothing.
    Fail,
    /// This call takes this long, then works.
    Delay(Duration),
    /// The disk is full after so many bytes of this call, and stays full until there is room. A
    /// rename, a deletion or a cut of a file needs no room, and works.
    FillAfter(usize),
    /// The power is cut after so many bytes of this call; every later call fails until the
    /// computer starts again.
    CutAfter(usize),
}

/// What a call writes.
enum Size {
    /// So many bytes, which need room.
    Bytes(usize),
    /// Only the names or the length of the files, which needs none.
    Names,
}

/// The error of every call without power.
const NO_POWER: DiskError = DiskError::Failed(ErrorKind::BrokenPipe);

#[derive(Debug, Default)]
struct State {
    files: BTreeMap<FileName, Vec<u8>>,
    locks: BTreeSet<FileName>,
    calls: usize,
    fault: Option<(usize, Fault)>,
    full: bool,
    off: bool,
    starts: usize,
}

/// A folder in memory. Its copies are the same folder.
#[derive(Clone, Debug, Default)]
pub struct SimulatedDisk {
    state: Arc<Mutex<State>>,
}

impl SimulatedDisk {
    /// An empty folder with no fault.
    pub fn new() -> Self {
        Self::default()
    }

    /// Make `fault` happen at the call number `call` from now, the next one being 0. Only the
    /// calls that change the disk are counted.
    pub fn fault_at(&self, call: usize, fault: Fault) {
        let mut state = self.state();
        state.fault = Some((state.calls + call, fault));
    }

    /// The calls that changed the disk, or tried to, so far.
    pub fn calls(&self) -> usize {
        self.state().calls
    }

    /// Make room again on a full disk.
    pub fn make_room(&self) {
        self.state().full = false;
    }

    /// Start the computer again after a power cut: the files stay, the locks do not.
    pub fn start_again(&self) {
        let mut state = self.state();
        state.off = false;
        state.fault = None;
        state.starts += 1;
        state.locks.clear();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Do one call that changes the disk of `size`: `change` receives the files
    /// and how many bytes it may write.
    fn change(&self, size: Size, change: impl FnOnce(&mut State, usize)) -> Result<(), DiskError> {
        let mut state = self.state();
        if state.off {
            return Err(NO_POWER);
        }
        let (size, writes) = match size {
            Size::Bytes(size) => (size, true),
            Size::Names => (1, false),
        };
        let call = state.calls;
        state.calls += 1;
        let fault = state.fault.filter(|(at, _)| *at == call).map(|(_, fault)| fault);
        match fault {
            Some(Fault::Fail) => return Err(DiskError::Failed(ErrorKind::Other)),
            Some(Fault::Delay(time)) => std::thread::sleep(time),
            Some(Fault::FillAfter(_)) if !writes => state.full = true,
            Some(Fault::FillAfter(bytes)) => {
                state.full = true;
                change(&mut state, bytes.min(size));
                return Err(DiskError::Full);
            }
            Some(Fault::CutAfter(bytes)) => {
                state.off = true;
                change(&mut state, bytes.min(size));
                return Err(NO_POWER);
            }
            None => {}
        }
        change(&mut state, size);
        Ok(())
    }

    /// Fail when a call that needs new room finds the disk full.
    fn need_room(&self) -> Result<(), DiskError> {
        if self.state().full {
            Err(DiskError::Full)
        } else {
            Ok(())
        }
    }

    fn present(&self, name: &FileName) -> Result<(), DiskError> {
        let present = self.state().files.contains_key(name);
        present.then_some(()).ok_or(DiskError::Missing)
    }
}

/// Gives a simulated lock back, unless the computer started again in between.
struct Held {
    disk: SimulatedDisk,
    name: FileName,
    start: usize,
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut state = self.disk.state();
        if state.starts == self.start {
            state.locks.remove(&self.name);
        }
    }
}

impl Disk for SimulatedDisk {
    fn reader(&self, name: &FileName) -> Result<Option<Box<dyn Read + Send>>, DiskError> {
        let state = self.state();
        if state.off {
            return Err(NO_POWER);
        }
        let content = state.files.get(name).cloned();
        Ok(content.map(|bytes| Box::new(Cursor::new(bytes)) as Box<dyn Read + Send>))
    }

    fn write(&self, name: &FileName, bytes: &[u8]) -> Result<(), DiskError> {
        self.need_room()?;
        self.change(Size::Bytes(bytes.len()), |state, allowed| {
            state.files.insert(name.clone(), bytes[..allowed].to_vec());
        })
    }

    fn append(&self, name: &FileName, bytes: &[u8], _sync: Sync) -> Result<(), DiskError> {
        self.need_room()?;
        self.change(Size::Bytes(bytes.len()), |state, allowed| {
            let content = state.files.entry(name.clone()).or_default();
            content.extend_from_slice(&bytes[..allowed]);
        })
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.present(name)?;
        self.change(Size::Names, |state, allowed| {
            let content = state.files.entry(name.clone()).or_default();
            if allowed > 0 {
                content.truncate(usize::try_from(length).unwrap_or(usize::MAX));
            }
        })
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.present(from)?;
        self.change(Size::Names, |state, allowed| {
            if allowed > 0
                && let Some(content) = state.files.remove(from)
            {
                state.files.insert(to.clone(), content);
            }
        })
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.change(Size::Names, |state, allowed| {
            if allowed > 0 {
                state.files.remove(name);
            }
        })
    }

    fn files(&self) -> Result<Vec<(FileName, u64)>, DiskError> {
        let state = self.state();
        if state.off {
            return Err(NO_POWER);
        }
        let sizes = state.files.iter();
        Ok(sizes
            .map(|(name, content)| (name.clone(), content.len() as u64))
            .collect())
    }

    fn lock(&self, name: &FileName) -> Result<Option<Lock>, DiskError> {
        let mut state = self.state();
        if state.off {
            return Err(NO_POWER);
        }
        if !state.locks.insert(name.clone()) {
            return Ok(None);
        }
        state.files.entry(name.clone()).or_default();
        let held = Held {
            disk: self.clone(),
            name: name.clone(),
            start: state.starts,
        };
        Ok(Some(Lock::holding(held)))
    }
}
