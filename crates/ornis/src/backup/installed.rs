//! The backups of this computer, made from its configuration and its doors.

use super::doors::{AskInstallation, BackupDoors};
use super::kept::BackupsFile;
use super::making::Backups;
use super::volumes::SystemVolumes;
use crate::run::Parts;
use crate::state::State;
use ornis_backup::Kept;
use ornis_configuration::Configuration;
use ornis_durable::{DocumentError, SystemDisk, SystemRoom};
use ornis_module::{Installation, Layout, Owner};
use ornis_services::DiskRows;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// The row in service of `layout`, from its sheets.
fn installed(layout: Layout) -> AskInstallation {
    Arc::new(move || {
        let sheets = DiskRows::new(layout.clone()).current_sheets().ok()?;
        // The memory of the computer decides nothing of a backup.
        Some(Installation::new(layout.clone(), sheets, 1))
    })
}

/// The backups of `configuration`; `None` without the office door.
pub fn backups_of(
    configuration: &Configuration,
    parts: &Parts,
    state: &State,
) -> Result<Option<Backups>, DocumentError> {
    let (Some(office), Some(helper)) = (parts.office.clone(), parts.backup_helper.clone()) else {
        return Ok(None);
    };
    let layout = office.layout().clone();
    let number = |number: u32| usize::try_from(number).unwrap_or(usize::MAX);
    Ok(Some(Backups {
        keep: Kept {
            daily: number(configuration.backup.daily_kept),
            weekly: number(configuration.backup.weekly_kept),
        },
        doors: BackupDoors {
            helper,
            volumes: Arc::new(SystemVolumes),
            kept: BackupsFile::open(state.disk.clone())?,
            record: state.record.clone(),
            own_exchange: Arc::new(SystemDisk::new(layout.exchange(Owner::Ornis))),
            has_copies: Arc::new(AtomicBool::new(true)),
            exchange: Arc::new(SystemRoom::new(layout.exchanges())),
            installation: installed(layout),
            clock: parts.clock.clone(),
            monotonic: parts.monotonic.clone(),
            zone: parts.zone.clone(),
            randomness: parts.randomness.clone(),
            office,
        },
    }))
}
