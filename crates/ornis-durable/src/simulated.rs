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
    /// rename, a deletion or a cut of a file needs no room, and works. What they give back is
    /// room again, in whole blocks only: a small file gives nothing back.
    FillAfter(usize),
    /// The same, and another program takes at once the room that is given back, until
    /// [`SimulatedDisk::make_room`].
    TakeAfter(usize),
    /// This call fails after so many bytes, and every later one that changes the disk fails and
    /// changes nothing, until [`SimulatedDisk::work_again`]. Reading works. The error is not that
    /// of a full disk.
    RefuseAfter(usize),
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

/// The bytes of a block, the unit in which a file takes room and gives it back.
const BLOCK: usize = 4_096;

/// The error of every call of a disk that refuses to change.
const REFUSES: DiskError = DiskError::Failed(ErrorKind::Other);

/// The error of every call without power.
const NO_POWER: DiskError = DiskError::Failed(ErrorKind::BrokenPipe);

#[derive(Debug, Default)]
struct State {
    files: BTreeMap<FileName, Vec<u8>>,
    locks: BTreeSet<FileName>,
    calls: usize,
    fault: Option<(usize, Fault)>,
    /// The free blocks of a disk that filled up; `None` when there is room for everything.
    room: Option<usize>,
    /// Whether another program takes the room that is given back.
    taken: bool,
    refuses: bool,
    off: bool,
    starts: usize,
}

impl State {
    /// Put `bytes` at the end of a file, as many as there is room for: whether they all fit.
    fn put(&mut self, name: &FileName, bytes: &[u8]) -> bool {
        let fitting = self.room.map_or(bytes.len(), |blocks| blocks.saturating_mul(BLOCK));
        let fitting = bytes.len().min(fitting);
        self.room = self.room.map(|blocks| blocks - fitting.div_ceil(BLOCK));
        let content = self.files.entry(name.clone()).or_default();
        content.extend_from_slice(&bytes[..fitting]);
        fitting == bytes.len()
    }

    /// Cut a file to `length` bytes, and give back the room of the whole blocks that go.
    fn cut(&mut self, name: &FileName, length: usize) {
        if let Some(content) = self.files.get_mut(name) {
            let gone = content.len().saturating_sub(length) / BLOCK;
            content.truncate(length);
            let gone = if self.taken { 0 } else { gone };
            self.room = self.room.map(|blocks| blocks + gone);
        }
    }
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
        let mut state = self.state();
        state.room = None;
        state.taken = false;
    }

    /// Take the changes again, after [`Fault::RefuseAfter`].
    pub fn work_again(&self) {
        self.state().refuses = false;
    }

    /// Start the computer again after a power cut: the files stay, the locks do not.
    pub fn start_again(&self) {
        let mut state = self.state();
        state.off = false;
        state.refuses = false;
        state.fault = None;
        state.starts += 1;
        state.locks.clear();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Do one call that changes the disk of `size`: `change` receives the files and how many bytes
    /// it may write, and says whether there was room for them.
    fn change(&self, size: Size, change: impl FnOnce(&mut State, usize) -> bool) -> Result<(), DiskError> {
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
        if state.refuses {
            return Err(REFUSES);
        }
        let fault = state.fault.filter(|(at, _)| *at == call).map(|(_, fault)| fault);
        if matches!(fault, Some(Fault::TakeAfter(_))) {
            state.taken = true;
        }
        match fault {
            Some(Fault::Fail) => return Err(REFUSES),
            Some(Fault::Delay(time)) => std::thread::sleep(time),
            Some(Fault::FillAfter(_) | Fault::TakeAfter(_)) if !writes => state.room = Some(0),
            Some(Fault::FillAfter(bytes) | Fault::TakeAfter(bytes)) => {
                change(&mut state, bytes.min(size));
                state.room = Some(0);
                return Err(DiskError::Full);
            }
            Some(Fault::RefuseAfter(bytes)) => {
                change(&mut state, bytes.min(size));
                state.refuses = true;
                return Err(REFUSES);
            }
            Some(Fault::CutAfter(bytes)) => {
                change(&mut state, bytes.min(size));
                state.off = true;
                return Err(NO_POWER);
            }
            None => {}
        }
        if change(&mut state, size) {
            Ok(())
        } else {
            Err(DiskError::Full)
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
        self.change(Size::Bytes(bytes.len()), |state, allowed| {
            state.cut(name, 0);
            state.put(name, &bytes[..allowed])
        })
    }

    fn overwrite(&self, name: &FileName) -> Result<(), DiskError> {
        self.present(name)?;
        let length = self.state().files.get(name).map_or(0, Vec::len);
        self.change(Size::Bytes(length), |state, allowed| {
            if let Some(content) = state.files.get_mut(name) {
                content.iter_mut().take(allowed).for_each(|byte| *byte = 0);
            }
            true
        })
    }

    fn append(&self, name: &FileName, bytes: &[u8], _sync: Sync) -> Result<(), DiskError> {
        self.change(Size::Bytes(bytes.len()), |state, allowed| {
            state.put(name, &bytes[..allowed])
        })
    }

    fn truncate(&self, name: &FileName, length: u64) -> Result<(), DiskError> {
        self.present(name)?;
        self.change(Size::Names, |state, allowed| {
            if allowed > 0 {
                state.cut(name, usize::try_from(length).unwrap_or(usize::MAX));
            }
            true
        })
    }

    fn rename(&self, from: &FileName, to: &FileName) -> Result<(), DiskError> {
        self.present(from)?;
        self.change(Size::Names, |state, allowed| {
            if allowed > 0
                && let Some(content) = state.files.remove(from)
            {
                state.cut(to, 0);
                state.files.insert(to.clone(), content);
            }
            true
        })
    }

    fn remove(&self, name: &FileName) -> Result<(), DiskError> {
        self.change(Size::Names, |state, allowed| {
            if allowed > 0 {
                state.cut(name, 0);
                state.files.remove(name);
            }
            true
        })
    }

    fn is_empty(&self) -> Result<bool, DiskError> {
        Ok(self.files()?.is_empty())
    }

    fn keep_private(&self, _files: &[FileName]) -> Result<(), DiskError> {
        Ok(())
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
