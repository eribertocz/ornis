//! The backups of this computer, made from its configuration and its doors.

use super::doors::{AskInstallation, BackupDoors};
use super::kept::BackupsFile;
use super::making::Backups;
use super::volumes::SystemVolumes;
use crate::pause::OfficePage;
use crate::run::Parts;
use crate::state::State;
use ornis_backup::Kept;
use ornis_configuration::Configuration;
use ornis_durable::{Disk, DocumentError, SystemDisk, SystemRoom};
use ornis_module::{Installation, Layout, Owner};
use ornis_record::Record;
use ornis_services::DiskRows;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// The row in service of `layout`, from its sheets.
fn installed(layout: Layout) -> AskInstallation {
    Arc::new(move || {
        let sheets = DiskRows::new(layout.clone()).current_sheets().ok()?;
        // The memory of the computer decides nothing of a backup.
        Some(Installation::new(layout.clone(), sheets, 1))
    })
}

/// What the backups take from this computer, with the `state` folder and the `record` in it; `None` without the office door.
pub fn doors_of(
    parts: &Parts,
    state: &Arc<dyn Disk>,
    record: &Arc<Mutex<Record>>,
) -> Result<Option<BackupDoors>, DocumentError> {
    let (Some(office), Some(helper)) = (parts.office.clone(), parts.backup_helper.clone()) else {
        return Ok(None);
    };
    let layout = office.layout().clone();
    let page = OfficePage {
        office: office.clone(),
        zone: parts.zone.clone(),
    };
    Ok(Some(BackupDoors {
        helper,
        page: Arc::new(page),
        volumes: Arc::new(SystemVolumes),
        kept: BackupsFile::open(state.clone())?,
        record: record.clone(),
        own_exchange: Arc::new(SystemDisk::new(layout.exchange(Owner::Ornis))),
        has_copies: Arc::new(AtomicBool::new(true)),
        exchange: Arc::new(SystemRoom::new(layout.exchanges())),
        installation: installed(layout),
        clock: parts.clock.clone(),
        monotonic: parts.monotonic.clone(),
        zone: parts.zone.clone(),
        randomness: parts.randomness.clone(),
        stopped: Default::default(),
        office,
    }))
}

/// The backups of `configuration`; `None` without the office door.
pub fn backups_of(
    configuration: &Configuration,
    parts: &Parts,
    state: &State,
) -> Result<Option<Backups>, DocumentError> {
    let number = |number: u32| usize::try_from(number).unwrap_or(usize::MAX);
    let doors = doors_of(parts, &state.disk, &state.record)?;
    Ok(doors.map(|doors| Backups {
        keep: Kept {
            daily: number(configuration.backup.daily_kept),
            weekly: number(configuration.backup.weekly_kept),
        }
        .into(),
        doors,
    }))
}
