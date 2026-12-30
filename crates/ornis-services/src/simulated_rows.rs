//! The programs of the rows in memory, for tests.

use crate::error::SystemError;
use crate::rows::{RowFiles, Rows};
use crate::simulated::Power;
use ornis_findings::Version;
use ornis_module::{Installation, Owner};
use ornis_release_sheet::ReleaseSheet;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Clone, Debug, Default)]
struct Row {
    parts: Vec<(Owner, ReleaseSheet)>,
    is_described: bool,
}

#[derive(Debug, Default)]
struct State {
    rows: BTreeMap<String, Row>,
    current: Option<String>,
    has_provider: bool,
    console: Option<String>,
}

/// The programs in memory. Its copies are the same.
#[derive(Clone, Debug, Default)]
pub struct SimulatedRows {
    power: Power,
    state: Arc<Mutex<State>>,
}

impl SimulatedRows {
    /// No row, in the computer of `power`.
    pub fn new(power: Power) -> Self {
        Self {
            power,
            ..Self::default()
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The versions of the rows whose programs are there.
    pub fn rows(&self) -> Vec<String> {
        self.state().rows.keys().cloned().collect()
    }

    /// Let every row bring the program of the bundled provider.
    pub fn bring_the_provider(&self) {
        self.state().has_provider = true;
    }

    /// The host of the console that everybody reads.
    pub fn console(&self) -> Option<String> {
        self.state().console.clone()
    }

    /// The row to which the stable path leads.
    pub fn current(&self) -> Option<String> {
        self.state().current.clone()
    }
}

impl Rows for SimulatedRows {
    fn unpack(&self, row: &Version, files: &RowFiles) -> Result<(), SystemError> {
        self.power.change(|| {
            let parts = files
                .parts
                .iter()
                .map(|part| (part.owner, part.sheet.clone()))
                .collect();
            self.state().has_provider |= files.provider.is_some();
            let unpacked = Row {
                parts,
                is_described: false,
            };
            self.state().rows.insert(row.as_str().to_owned(), unpacked);
            Ok(())
        })
    }

    fn describe(&self, row: &Version, _installation: &Installation) -> Result<(), SystemError> {
        self.power.change(|| {
            let mut state = self.state();
            let row = state.rows.get_mut(row.as_str());
            row.ok_or(SystemError::Failed(ErrorKind::NotFound, None))?.is_described = true;
            Ok(())
        })
    }

    fn switch(&self, row: &Version) -> Result<(), SystemError> {
        self.power.change(|| {
            let mut state = self.state();
            if !state.rows.get(row.as_str()).is_some_and(|row| row.is_described) {
                return Err(SystemError::Failed(ErrorKind::NotFound, None));
            }
            state.current = Some(row.as_str().to_owned());
            Ok(())
        })
    }

    fn sheets(&self, row: &Version) -> Result<Vec<ReleaseSheet>, SystemError> {
        let state = self.state();
        let row = state.rows.get(row.as_str());
        let row = row.ok_or(SystemError::Failed(ErrorKind::NotFound, None))?;
        let modules = row.parts.iter().filter(|(owner, _)| *owner != Owner::Ornis);
        Ok(modules.map(|(_, sheet)| sheet.clone()).collect())
    }

    fn has_provider(&self, row: &Version) -> bool {
        let state = self.state();
        state.rows.contains_key(row.as_str()) && state.has_provider
    }

    fn publish_console(&self, host: Option<&str>) -> Result<(), SystemError> {
        self.power.change(|| {
            self.state().console = host.map(str::to_owned);
            Ok(())
        })
    }

    fn remove_all(&self) -> Result<(), SystemError> {
        self.power.change(|| {
            *self.state() = State::default();
            Ok(())
        })
    }
}
