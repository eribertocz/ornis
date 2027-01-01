//! Operation 8: a folder that a person chose for the backups or the seals (PRC-5.2).

use crate::message::{Told, Usage};
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_services::{Inside, SystemError, may_be_chosen, system_folders};
use ornis_updater_files::Installed;
use std::path::Path;

/// Why the system did not take a folder.
fn refused(error: SystemError) -> Refusal {
    match error {
        SystemError::Taken(_) => Refusal::FolderRefused(None),
        SystemError::Unfit(unfit) => Refusal::FolderRefused(Some(unfit)),
        other => Refusal::System(other),
    }
}

/// Whether `name` is that of a backup or of an archive (BKP-2.1, BKP-5.2), such as `ornis-backup-20261226T023000Z.age`.
fn is_a_backup(name: &str) -> bool {
    let rest = ["ornis-backup-", "ornis-archive-"]
        .iter()
        .find_map(|start| name.strip_prefix(start));
    let Some(instant) = rest.and_then(|rest| rest.strip_suffix(".age")) else {
        return false;
    };
    let is_right = |(place, letter): (usize, u8)| match place {
        8 => letter == b'T',
        15 => letter == b'Z',
        _ => letter.is_ascii_digit(),
    };
    instant.len() == 16 && instant.bytes().enumerate().all(is_right)
}

impl Updater {
    /// Make the folder for `usage` inside `folder`, for the account of `ornis` alone; or only let it read the one that is there.
    pub(crate) fn allow_folder(&self, installed: &Installed, folder: &str, usage: Usage) -> Result<Told, Refusal> {
        let (chosen, system) = (Path::new(folder), system_folders());
        let may_be_chosen = |folder: &Path| may_be_chosen(folder, &self.layout, &system);
        if !may_be_chosen(chosen) {
            return Err(Refusal::FolderRefused(None));
        }
        let inside = Inside {
            name: usage.folder(),
            services: &self.installation(installed)?.services(),
            may_be_chosen: &may_be_chosen,
        };
        if usage == Usage::ReadBackups {
            let is_there = self
                .ground
                .let_read_inside(chosen, &inside, &is_a_backup)
                .map_err(refused)?;
            return if is_there {
                Ok(Told::default())
            } else {
                Err(Refusal::FolderWithoutBackups)
            };
        }
        // The backups are encrypted and signed; the seals are neither (BKP-4.5).
        let may_lack_owners = matches!(usage, Usage::Backups);
        let made = self.ground.make_inside_a_disk(chosen, &inside, may_lack_owners);
        let keeps_owners = made.map_err(refused)?;
        self.manager.allow_folder(usage.name(), &chosen.join(usage.folder()))?;
        Ok(Told {
            keeps_owners: Some(keeps_owners),
            ..Told::default()
        })
    }
}
