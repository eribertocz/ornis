//! Operation 8: a folder that a person chose for the backups or the seals (PRC-5.2).

use crate::message::Usage;
use crate::refusal::Refusal;
use crate::updater::Updater;
use ornis_services::{Inside, SystemError, may_be_chosen, system_folders};
use ornis_updater_files::Installed;
use std::path::Path;

impl Updater {
    /// Make the folder for `usage` inside `folder`, for the account of `ornis` alone.
    pub(crate) fn allow_folder(&self, installed: &Installed, folder: &str, usage: Usage) -> Result<(), Refusal> {
        let (chosen, system) = (Path::new(folder), system_folders());
        let may_be_chosen = |folder: &Path| may_be_chosen(folder, &self.layout, &system);
        if !may_be_chosen(chosen) {
            return Err(Refusal::FolderRefused);
        }
        let inside = Inside {
            name: usage.folder(),
            services: &self.installation(installed)?.services(),
            may_be_chosen: &may_be_chosen,
        };
        self.ground.make_inside(chosen, &inside).map_err(|error| match error {
            SystemError::Taken(_) => Refusal::FolderRefused,
            other => Refusal::System(other),
        })?;
        Ok(self.manager.allow_folder(usage.name(), &chosen.join(usage.folder()))?)
    }
}
