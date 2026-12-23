//! The folders and the secret files in memory, for tests.

use crate::error::SystemError;
use crate::ground::Ground;
use crate::simulated::Power;
use ornis_module::{Folder, Owner};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default)]
struct State {
    folders: BTreeMap<PathBuf, Folder>,
    foreign: Vec<PathBuf>,
    secrets: BTreeMap<PathBuf, (Owner, Vec<u8>)>,
    inside: Vec<PathBuf>,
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

    /// The paths of the folders.
    pub fn folders(&self) -> Vec<PathBuf> {
        self.state().folders.keys().cloned().collect()
    }

    /// The secret files, each with its owner and its content.
    pub fn secrets(&self) -> BTreeMap<PathBuf, (Owner, Vec<u8>)> {
        self.state().secrets.clone()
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
        folders.iter().try_for_each(|folder| self.refuse_taken(&folder.path))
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
                state.secrets.retain(|path, _| !path.starts_with(&folder.path));
                Ok(())
            })?;
        }
        Ok(())
    }

    fn write_secret(&self, owner: Owner, path: &Path, bytes: &[u8]) -> Result<(), SystemError> {
        self.power.change(|| {
            let mut state = self.state();
            let parent = path.parent().is_some_and(|parent| state.folders.contains_key(parent));
            if !parent {
                return Err(SystemError::Failed(ErrorKind::NotFound));
            }
            state.secrets.insert(path.to_owned(), (owner, bytes.to_vec()));
            Ok(())
        })
    }

    fn has_secret(&self, path: &Path) -> Result<bool, SystemError> {
        Ok(self.state().secrets.contains_key(path))
    }

    fn make_inside(&self, chosen: &Path, name: &str) -> Result<(), SystemError> {
        self.power.change(|| {
            self.refuse_taken(chosen)?;
            self.state().inside.push(chosen.join(name));
            Ok(())
        })
    }
}
