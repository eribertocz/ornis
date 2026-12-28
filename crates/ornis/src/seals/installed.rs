//! The outside copy of this computer, made from its configuration and its doors.

use super::copying::{Copies, Kind, SealDoors};
use super::folder::SystemSealFolders;
use super::running::RunningSeals;
use super::stamps::StampsFile;
use super::system_roots::StoredRoots;
use super::way::StampsElsewhere;
use crate::run::Parts;
use crate::state::State;
use ornis_configuration::{Configuration, OutsideCopy};
use ornis_outbound::{List, Outbound, system_tls};
use std::sync::Arc;

/// What the copies take from this computer; `None` without the office door.
pub fn doors_of(configuration: &Configuration, parts: &Parts, state: &State) -> Option<SealDoors> {
    let office = parts.office.as_ref()?;
    let tls = system_tls().ok()?;
    let (known, of_proxy) = (configuration.clone(), tls.clone());
    let door = move |others| Outbound::new(&known, List::new(&known, others), of_proxy.clone());
    Some(SealDoors {
        stamping: Arc::new(StampsElsewhere::new(Box::new(door), tls)),
        roots: Arc::new(StoredRoots),
        folders: Arc::new(SystemSealFolders),
        stamps: StampsFile::new(state.disk.clone()),
        state: state.disk.clone(),
        record: state.record.clone(),
        randomness: parts.randomness.clone(),
        updater: office.updater.clone(),
    })
}

/// The kind that `configuration` has whole.
fn kind_of(configuration: &Configuration) -> Option<Kind> {
    let seals = &configuration.seals;
    match seals.outside_copy? {
        OutsideCopy::Timestamp => seals.timestamp_services.clone().map(Kind::Stamps),
        OutsideCopy::Folder => seals.folder.clone().map(Kind::Folder),
        OutsideCopy::NotWanted => None,
    }
}

/// The outside copy of `configuration`, followed from now on; `None` without the office door.
pub fn seals_of(configuration: &Configuration, parts: &Parts, state: &State) -> Option<RunningSeals> {
    let doors = doors_of(configuration, parts, state)?;
    let copies = kind_of(configuration).map(|kind| Copies { doors, kind });
    let (chosen, hour) = (configuration.seals.outside_copy, configuration.quiet_hour);
    Some(RunningSeals::new(chosen, copies, hour, parts.monotonic.clone()))
}
