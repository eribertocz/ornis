//! The folders and the secret files in memory, for tests.

use crate::error::{SystemError, Unfit};
use crate::ground::{Ground, Inside};
use crate::simulated::Power;
use ornis_module::{Folder, Owner, ServiceName};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default)]
struct State {
    folders: BTreeMap<PathBuf, Folder>,
    foreign: Vec<PathBuf>,
    secrets: BTreeMap<PathBuf, (Owner, Vec<u8>)>,
    inside: Vec<PathBuf>,
    /// The folders with backups of a person, and those that `ornis` was let read.
    with_backups: BTreeSet<PathBuf>,
    readable: BTreeSet<PathBuf>,
    filled: Vec<PathBuf>,
    held: BTreeMap<PathBuf, String>,
    spellings: BTreeMap<PathBuf, PathBuf>,
    unfit: BTreeMap<PathBuf, Unfit>,
    opened: BTreeSet<(PathBuf, ServiceName)>,
}

/// The ground in memory. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedGround {
    power: Power,
    state: Arc<Mutex<State>>,
}

impl SimulatedGround {
    /// A ground without folders, in the computer of `power`.
    pub fn new(power: Power) -> Self {
        Self {
            power,
            ..Self::default()
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Let a person make `path`, a folder or a link.
    pub fn take(&self, path: impl Into<PathBuf>) {
        self.state().foreign.push(path.into());
    }

    /// Let the folder `path` of the system hold a file that is not of the installation.
    pub fn fill(&self, path: impl Into<PathBuf>) {
        self.state().filled.push(path.into());
    }

    /// Let the folder `path` of an installation hold `text`, which follows it wherever it goes.
    pub fn hold(&self, path: impl Into<PathBuf>, text: &str) {
        self.state().held.insert(path.into(), text.to_owned());
    }

    /// What the folder `path` holds.
    pub fn held(&self, path: &Path) -> Option<String> {
        self.state().held.get(path).cloned()
    }

    /// Let `path` be another spelling of the folder `real`.
    pub fn spell(&self, path: impl Into<PathBuf>, real: impl Into<PathBuf>) {
        self.state().spellings.insert(path.into(), real.into());
    }

    /// Let the disk of the folder `path` of a person not serve.
    pub fn unfit(&self, path: impl Into<PathBuf>, unfit: Unfit) {
        self.state().unfit.insert(path.into(), unfit);
    }

    /// The folders of the system that still hold what is not of the installation.
    pub fn filled(&self) -> Vec<PathBuf> {
        self.state().filled.clone()
    }

    /// The paths of the folders.
    pub fn folders(&self) -> Vec<PathBuf> {
        self.state().folders.keys().cloned().collect()
    }

    /// The secret files, each with its owner and its content.
    pub fn secrets(&self) -> BTreeMap<PathBuf, (Owner, Vec<u8>)> {
        self.state().secrets.clone()
    }

    /// Let the secret file `path`, which is there, hold `bytes`, as what a cut or a person left.
    pub fn put_secret(&self, path: &Path, bytes: &[u8]) {
        if let Some((_, content)) = self.state().secrets.get_mut(path) {
            *content = bytes.to_vec();
        }
    }

    /// The secret files that another service reads too.
    pub fn opened(&self) -> BTreeSet<(PathBuf, ServiceName)> {
        self.state().opened.clone()
    }

    /// Let the folder `path` of a person have another one with backups.
    pub fn put_backups(&self, path: impl Into<PathBuf>) {
        self.state().with_backups.insert(path.into());
    }

    /// The folders that `ornis` was let read.
    pub fn readable(&self) -> BTreeSet<PathBuf> {
        self.state().readable.clone()
    }

    /// Whether `chosen` may not be chosen, by the path that the system gives for it.
    fn is_closed(&self, chosen: &Path, inside: &Inside<'_>) -> bool {
        let state = self.state();
        let real = state.spellings.get(chosen).cloned().unwrap_or(chosen.to_owned());
        let is_of_ornis = state.inside.iter().any(|made| real.starts_with(made));
        is_of_ornis || !(inside.may_be_chosen)(&real)
    }

    /// The folders made inside those of a person.
    pub fn inside(&self) -> Vec<PathBuf> {
        self.state().inside.clone()
    }

    fn refuse_taken(&self, path: &Path) -> Result<(), SystemError> {
        let taken = self.state().foreign.iter().any(|foreign| path.starts_with(foreign));
        if taken {
            Err(SystemError::Taken(path.to_owned()))
        } else {
            Ok(())
        }
    }
}

impl Ground for SimulatedGround {
    fn check(&self, folders: &[Folder]) -> Result<(), SystemError> {
        for folder in folders {
            self.refuse_taken(&folder.path)?;
            if self.state().filled.contains(&folder.path) {
                return Err(SystemError::Taken(folder.path.clone()));
            }
        }
        Ok(())
    }

    fn make(&self, folders: &[Folder]) -> Result<(), SystemError> {
        for folder in folders {
            self.power.change(|| {
                self.refuse_taken(&folder.path)?;
                self.state().folders.insert(folder.path.clone(), folder.clone());
                Ok(())
            })?;
        }
        Ok(())
    }

    fn remove(&self, folders: &[Folder]) -> Result<(), SystemError> {
        for folder in folders.iter().rev() {
            self.power.change(|| {
                let mut state = self.state();
                state.folders.remove(&folder.path);
                state.held.retain(|path, _| !path.starts_with(&folder.path));
                state.filled.retain(|path| !path.starts_with(&folder.path));
                state.secrets.retain(|path, _| !path.starts_with(&folder.path));
                state.opened.retain(|(path, _)| !path.starts_with(&folder.path));
                Ok(())
            })?;
        }
        Ok(())
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<(), SystemError> {
        self.power.change(|| {
            let mut state = self.state();
            if state.folders.contains_key(to) {
                return Err(SystemError::Failed(ErrorKind::AlreadyExists, None));
            }
            let mut folder = state
                .folders
                .remove(from)
                .ok_or(SystemError::Failed(ErrorKind::NotFound, None))?;
            folder.path = to.to_owned();
            state.folders.insert(to.to_owned(), folder);
            let held = state.held.remove(from);
            held.map(|held| state.held.insert(to.to_owned(), held));
            Ok(())
        })
    }

    fn has_folder(&self, path: &Path) -> Result<bool, SystemError> {
        Ok(self.state().folders.contains_key(path))
    }

    fn bytes_in(&self, path: &Path) -> Result<u64, SystemError> {
        Ok(self.state().held.get(path).map_or(0, |held| held.len() as u64))
    }

    fn remove_secret(&self, folder: &Folder, name: &str) -> Result<(), SystemError> {
        self.power.change(|| {
            self.state().secrets.remove(&folder.path.join(name));
            Ok(())
        })
    }

    fn write_secrets(&self, folder: &Folder, files: &[(&str, &[u8])]) -> Result<(), SystemError> {
        // Beside the old ones first: a failure here leaves every old one.
        self.power.change(|| {
            let is_there = self.state().folders.contains_key(&folder.path);
            // No secret folder has another inside.
            let is_whole = files.iter().all(|(name, _)| !name.contains('/'));
            (is_there && is_whole)
                .then_some(())
                .ok_or(SystemError::Failed(ErrorKind::NotFound, None))
        })?;
        for (name, bytes) in files {
            self.power.change(|| {
                let secret = (folder.owner, bytes.to_vec());
                let (mut state, file) = (self.state(), folder.path.join(name));
                // What takes the place of a file has only the readers of its folder.
                state.opened.retain(|(opened, _)| *opened != file);
                state.secrets.insert(file, secret);
                Ok(())
            })?;
        }
        Ok(())
    }

    fn open_secret(&self, folder: &Folder, name: &str, reader: &ServiceName) -> Result<(), SystemError> {
        let file = folder.path.join(name);
        if !self.has_secret(&file)? {
            return Ok(());
        }
        self.power.change(|| {
            self.state().opened.insert((file, reader.clone()));
            Ok(())
        })
    }

    fn has_secret(&self, path: &Path) -> Result<bool, SystemError> {
        Ok(self.state().secrets.contains_key(path))
    }

    fn read_secret(&self, path: &Path) -> Result<Option<Vec<u8>>, SystemError> {
        Ok(self.state().secrets.get(path).map(|(_, bytes)| bytes.clone()))
    }

    fn make_inside_a_disk(
        &self,
        chosen: &Path,
        inside: &Inside<'_>,
        may_lack_owners: bool,
    ) -> Result<bool, SystemError> {
        self.power.change(|| {
            self.refuse_taken(chosen)?;
            if self.is_closed(chosen, inside) {
                return Err(SystemError::Taken(chosen.to_owned()));
            }
            let mut state = self.state();
            let unfit = state.unfit.get(chosen).copied();
            if let Some(unfit) = unfit.filter(|unfit| *unfit != Unfit::NoOwners || !may_lack_owners) {
                return Err(SystemError::Unfit(unfit));
            }
            state.inside.push(chosen.join(inside.name));
            Ok(unfit.is_none())
        })
    }

    /// One that was made here counts as used, until its disk is out.
    fn was_used(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        self.refuse_taken(chosen)?;
        Ok(self.state().inside.contains(&chosen.join(inside.name)))
    }

    fn let_read_backups(&self, chosen: &Path, inside: &Inside<'_>) -> Result<bool, SystemError> {
        self.power.change(|| {
            self.refuse_taken(chosen)?;
            if self.is_closed(chosen, inside) {
                return Err(SystemError::Taken(chosen.to_owned()));
            }
            let (mut state, folder) = (self.state(), chosen.join(inside.name));
            let is_there = state.with_backups.contains(chosen) || state.inside.contains(&folder);
            if is_there {
                state.readable.insert(folder);
            }
            Ok(is_there)
        })
    }
}
