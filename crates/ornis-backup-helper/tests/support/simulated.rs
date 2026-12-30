//! The folders of an installation in memory, the test implementation of their door (ARC-2.2), with whatever a hostile module puts
//! in them.
#![allow(dead_code, reason = "a test module, of which each test file uses a part")]

use ornis_backup::{BackupError, Names};
use ornis_backup_helper::{Filling, Found, LeftOut, Places, SmallFiles, Visit, aside};
use ornis_module::Folder;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What has a name in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Thing {
    /// A file with this content.
    File(Vec<u8>),
    /// A folder that holds nothing.
    EmptyFolder,
    /// A link, a device, a pipe, a socket, or a file of another account.
    Hostile,
}

#[derive(Debug, Default)]
struct State {
    /// What is in each folder, by its path in it.
    folders: BTreeMap<PathBuf, BTreeMap<String, Thing>>,
    /// The folders that no module opens now.
    closed: Vec<PathBuf>,
    /// The bytes that may still be written.
    room: Option<usize>,
    /// The folders that cannot be emptied, because their module holds something open.
    held: Vec<PathBuf>,
    /// Those that are so after the next time.
    held_later: Vec<PathBuf>,
    /// How many calls work before one fails.
    works: Option<usize>,
}

impl State {
    /// What the folder `path` holds: one of the installation, or one inside of it.
    fn held_at(&self, path: &Path) -> BTreeMap<String, Thing> {
        if let Some(held) = self.folders.get(path) {
            return held.clone();
        }
        let above = path
            .ancestors()
            .find_map(|above| Some((above, self.folders.get(above)?)));
        let Some((above, held)) = above else {
            return BTreeMap::new();
        };
        let inside = path.strip_prefix(above).unwrap_or(path).to_string_lossy();
        let inside = format!("{}/", inside.replace('\\', "/"));
        let held = held.iter();
        held.filter_map(|(path, thing)| Some((path.strip_prefix(&inside)?.to_owned(), thing.clone())))
            .collect()
    }

    fn take_room(&mut self, bytes: usize) -> Result<(), BackupError> {
        if let Some(room) = self.room.as_mut() {
            let left = room.checked_sub(bytes);
            *room = left.ok_or(BackupError::System(ErrorKind::StorageFull))?;
        }
        Ok(())
    }

    /// Empty the folder `exchange`.
    fn renew(&mut self, exchange: &Folder) -> Result<(), BackupError> {
        if self.held.contains(&exchange.path) {
            return Err(BackupError::System(ErrorKind::ResourceBusy));
        }
        if self.held_later.contains(&exchange.path) {
            self.held_later.retain(|held| *held != exchange.path);
            self.held.push(exchange.path.clone());
        }
        self.folders.remove(&exchange.path);
        Ok(())
    }
}

/// The folders in memory. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedPlaces(Arc<Mutex<State>>);

impl SimulatedPlaces {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Put `thing` at `path` of the folder `folder`.
    pub fn put(&self, folder: &Path, path: &str, thing: Thing) {
        let mut state = self.state();
        let folder = state.folders.entry(folder.to_owned()).or_default();
        folder.insert(path.to_owned(), thing);
    }

    /// What the folder `folder` holds.
    pub fn held(&self, folder: &Path) -> BTreeMap<String, Thing> {
        self.state().folders.get(folder).cloned().unwrap_or_default()
    }

    /// Whether the folder `folder` is closed to its module.
    pub fn is_closed(&self, folder: &Path) -> bool {
        self.state().closed.iter().any(|closed| closed == folder)
    }

    /// Everything that every folder holds.
    pub fn all(&self) -> BTreeMap<PathBuf, BTreeMap<String, Thing>> {
        self.state().folders.clone()
    }

    /// Let nobody empty the folder `folder`.
    pub fn hold(&self, folder: &Path) {
        self.state().held.push(folder.to_owned());
    }

    /// The same, once it was emptied one time more.
    pub fn hold_after_the_next(&self, folder: &Path) {
        self.state().held_later.push(folder.to_owned());
    }

    /// Let only `bytes` more be written.
    pub fn fill_up_after(&self, bytes: usize) {
        self.state().room = Some(bytes);
    }

    /// Let the call after the next `calls` fail, and none after it.
    pub fn fail_after(&self, calls: usize) {
        self.state().works = Some(calls);
    }

    /// The disk that fails once, at the call that a test chose.
    fn works(&self) -> Result<MutexGuard<'_, State>, BackupError> {
        let mut state = self.state();
        match state.works {
            Some(0) => {
                state.works = None;
                Err(BackupError::System(ErrorKind::Other))
            }
            works => {
                state.works = works.map(|works| works - 1);
                Ok(state)
            }
        }
    }
}

/// `path` in the order of the whole paths, where a folder counts with its `/`.
fn whole(path: &str, thing: &Thing) -> String {
    let end = if *thing == Thing::EmptyFolder { "/" } else { "" };
    format!("{path}{end}")
}

impl Places for SimulatedPlaces {
    fn read(&self, folder: &Folder, left_out: LeftOut<'_>, visit: Visit<'_>) -> Result<(), BackupError> {
        let held = self.works()?.held_at(&folder.path);
        let mut held: Vec<(String, Thing)> = held.into_iter().collect();
        held.sort_by_key(|(path, thing)| whole(path, thing));
        let mut names = Names::default();
        for (path, thing) in held {
            if left_out(path.split('/').next().unwrap_or_default()) {
                continue;
            }
            names.add(&path)?;
            match thing {
                Thing::File(content) => {
                    let bytes = content.len() as u64;
                    let content = &mut content.as_slice();
                    visit(&path, Found::File { bytes, content })?;
                }
                Thing::EmptyFolder => visit(&path, Found::EmptyFolder)?,
                Thing::Hostile => return Err(BackupError::Content(path)),
            }
        }
        Ok(())
    }

    fn bytes(&self, folder: &Folder) -> Result<u64, BackupError> {
        let state = self.works()?;
        let held = state.folders.get(&folder.path).into_iter().flat_map(BTreeMap::values);
        let bytes = held.map(|thing| match thing {
            Thing::File(content) => content.len() as u64,
            Thing::EmptyFolder | Thing::Hostile => 0,
        });
        Ok(bytes.sum())
    }

    fn room(&self, _: &Folder) -> Result<u64, BackupError> {
        let room = self.works()?.room;
        Ok(room.map_or(u64::MAX, |room| room as u64))
    }

    fn is_there(&self, folder: &Folder) -> Result<bool, BackupError> {
        Ok(self.works()?.folders.contains_key(&folder.path))
    }

    fn set_aside(&self, folder: &Folder) -> Result<(), BackupError> {
        let (mut state, before) = (self.works()?, aside(folder).path);
        if !state.folders.contains_key(&before) {
            let held = state.folders.remove(&folder.path).unwrap_or_default();
            state.folders.insert(before, held);
        }
        Ok(())
    }

    fn bring_back(&self, folder: &Folder) -> Result<(), BackupError> {
        let mut state = self.works()?;
        if let Some(held) = state.folders.remove(&aside(folder).path) {
            state.folders.insert(folder.path.clone(), held);
        }
        Ok(())
    }

    fn forget_aside(&self, folder: &Folder) -> Result<(), BackupError> {
        self.works()?.folders.remove(&aside(folder).path);
        Ok(())
    }

    fn take_place(&self, from: &Folder, to: &Folder) -> Result<(), BackupError> {
        let mut state = self.works()?;
        let held = state.folders.remove(&from.path).unwrap_or_default();
        state.folders.insert(to.path.clone(), held);
        Ok(())
    }

    fn replace(&self, folder: &Folder, files: &SmallFiles, left_out: LeftOut<'_>) -> Result<(), BackupError> {
        // One call for each file: a cut or a full disk comes between any two of them.
        for (name, content) in files {
            let mut state = self.works()?;
            state.take_room(content.len())?;
            let held = state.folders.entry(folder.path.clone()).or_default();
            held.insert(name.clone(), Thing::File(content.to_vec()));
        }
        let mut state = self.works()?;
        let held = state.folders.entry(folder.path.clone()).or_default();
        held.retain(|name, _| files.contains_key(name) || left_out(name));
        Ok(())
    }

    fn empty(&self, exchange: &Folder) -> Result<(), BackupError> {
        let mut state = self.works()?;
        state.renew(exchange)?;
        state.closed.retain(|closed| *closed != exchange.path);
        Ok(())
    }

    fn close(&self, exchange: &Folder) -> Result<Box<dyn Filling>, BackupError> {
        let mut state = self.works()?;
        state.renew(exchange)?;
        state.closed.push(exchange.path.clone());
        Ok(Box::new(Closed(self.clone(), exchange.path.clone())))
    }

    fn give(&self, exchange: &Folder) -> Result<(), BackupError> {
        self.works()?.closed.retain(|closed| *closed != exchange.path);
        Ok(())
    }
}

/// A folder that is closed to its module.
struct Closed(SimulatedPlaces, PathBuf);

impl Closed {
    fn add(&self, path: &str, thing: Thing) -> Result<(), BackupError> {
        Names::default().add(path)?;
        let mut state = self.0.works()?;
        if let Thing::File(content) = &thing {
            state.take_room(content.len())?;
        }
        let folder = state.folders.entry(self.1.clone()).or_default();
        // A folder with something in it is not an empty one.
        folder.retain(|known, thing| *thing != Thing::EmptyFolder || !path.starts_with(&format!("{known}/")));
        folder.insert(path.to_owned(), thing);
        Ok(())
    }
}

impl Filling for Closed {
    fn empty_folder(&mut self, path: &str) -> Result<(), BackupError> {
        self.add(path, Thing::EmptyFolder)
    }

    fn file(&mut self, path: &str, content: &mut dyn Read) -> Result<(), BackupError> {
        let mut bytes = Vec::new();
        content.read_to_end(&mut bytes)?;
        self.add(path, Thing::File(bytes))
    }
}
