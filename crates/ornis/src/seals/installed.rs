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
use ornis_durable::Disk;
use ornis_local_call::Caller;
use ornis_outbound::{List, Outbound, system_tls};
use ornis_random::Randomness;
use ornis_record::Record;
use std::sync::{Arc, Mutex};

/// What the copies take from this computer; `None` without the office door.
pub fn doors_of(configuration: &Configuration, parts: &Parts, state: &State) -> Option<SealDoors> {
    let updater = parts.office.as_ref()?.updater.clone();
    doors_with(
        configuration,
        updater,
        parts.randomness.clone(),
        (&state.disk, &state.record),
    )
}

/// What copies the head of the `record` of the folder `state` outside, for each configuration that has a whole kind.
pub fn copies_of(
    parts: &Parts,
    state: &Arc<dyn Disk>,
    record: &Arc<Mutex<Record>>,
) -> impl Fn(&Configuration) -> Option<Copies> + Send + Sync + use<> {
    let updater = parts.office.as_ref().map(|office| office.updater.clone());
    let (randomness, state, record) = (parts.randomness.clone(), state.clone(), record.clone());
    move |configuration| {
        let kind = kind_of(configuration)?;
        let doors = doors_with(configuration, updater.clone()?, randomness.clone(), (&state, &record))?;
        Some(Copies { doors, kind })
    }
}

fn doors_with(
    configuration: &Configuration,
    updater: Arc<dyn Caller>,
    randomness: Arc<dyn Randomness + Send + Sync>,
    (state, record): (&Arc<dyn Disk>, &Arc<Mutex<Record>>),
) -> Option<SealDoors> {
    let tls = system_tls().ok()?;
    let (known, of_proxy) = (configuration.clone(), tls.clone());
    let door = move |others| Outbound::new(&known, List::new(&known, others), of_proxy.clone());
    Some(SealDoors {
        stamping: Arc::new(StampsElsewhere::new(Box::new(door), tls)),
        roots: Arc::new(StoredRoots),
        folders: Arc::new(SystemSealFolders),
        stamps: StampsFile::new(state.clone()),
        state: state.clone(),
        record: record.clone(),
        randomness,
        updater,
    })
}

/// The kind that `configuration` has whole.
fn kind_of(configuration: &Configuration) -> Option<Kind> {
    let seals = &configuration.seals;
    match seals.outside_copy? {
        OutsideCopy::Timestamp => Some(Kind::Stamps(seals.timestamp_services.clone())),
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
