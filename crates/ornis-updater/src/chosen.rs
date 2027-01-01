//! Operation 8: a folder that a person chose for the backups or the seals (PRC-5.2).

use crate::message::{Told, Usage};
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_services::{Inside, SystemError, may_be_chosen, system_folders};
use ornis_updater_files::Installed;
use std::path::Path;

impl Updater {
    /// Make the folder for `usage` inside `folder`, for the account of `ornis` alone; or only give it again what
    /// it used before, or let it read the one that is there.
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
        let done = match usage {
            Usage::ReadBackups => self.ground.let_read_backups(chosen, &inside),
            Usage::BackupsAgain | Usage::SealsAgain => self.ground.give_again(chosen, &inside),
            // The backups are encrypted and signed; the seals are neither (BKP-4.5).
            _ => self.ground.make_inside_a_disk(chosen, &inside, usage == Usage::Backups),
        };
        let is_so = done.map_err(|error| match error {
            SystemError::Taken(_) => Refusal::FolderRefused(None),
            SystemError::Unfit(unfit) => Refusal::FolderRefused(Some(unfit)),
            other => Refusal::System(other),
        })?;
        if usage == Usage::ReadBackups {
            return is_so.then(Told::default).ok_or(Refusal::FolderWithoutBackups);
        }
        // Its name in the service manager is that of the folder without `ornis-`.
        self.manager
            .allow_folder(inside.name.trim_start_matches("ornis-"), &chosen.join(inside.name))?;
        Ok(Told {
            keeps_owners: Some(is_so),
            ..Told::default()
        })
    }
}
