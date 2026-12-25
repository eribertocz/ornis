//! Operations 9 and 11: the bundled provider on or off, and its data in a new folder (IDP-4.2, IDP-4.7).
//!
//! The provider refuses to start for a time after an end by force. Its data are then copied, by its own program
//! and with its own account, to a new folder that takes the place of the old one. There is always one whole
//! folder in use: what is undone gives the old one back, and what is finished deletes it.

use crate::kept::{Installed, Renewal};
use crate::refusal::Refusal;
use crate::secrets::folder_of;
use crate::updater::Updater;
use ornis_clock::Deadline;
use ornis_durable::Version;
use ornis_module::{
    Folder, Hosted, Installation, Owner, ProviderPlace, Role, Service, provider_folders, provider_secret,
};
use ornis_random::TaskIdentifier;
use ornis_services::Phase;
use std::time::Duration;

/// The longest wait until the provider answers from its new folder.
const LONGEST_START: Duration = Duration::from_secs(180);
/// The time between two looks at it.
const LOOK: Duration = Duration::from_millis(500);
/// The room that a renewal leaves free besides both copies of the data.
const MARGIN: u64 = 200_000_000;
/// The bytes of the key of its data.
const KEY_BYTES: u8 = 32;

/// The services of the provider in `installation`: the one that serves, and its commands.
fn services_of(installation: &Installation) -> Vec<Service> {
    let services = installation.services().into_iter();
    services.filter(|service| service.owner == Owner::Provider).collect()
}

impl Updater {
    /// Operation 9. Turned off, nothing of it is left but its program, its account and its service, which
    /// does not start (IDP-4.2).
    pub(crate) fn turn_provider(&self, installed: &Installed, on: bool) -> Result<(), Refusal> {
        let installation = self.installation(installed)?.with_provider(Some(true));
        if !self.has_provider(installed) {
            return Err(Refusal::Unknown);
        }
        let folders = provider_folders(&self.layout);
        let kept = Installed {
            provider: on,
            ..installed.clone()
        };
        if on {
            self.ground.make(&folders)?;
            let place = self.layout.provider_secret(provider_secret::ENCRYPTION_KEY);
            if !self.ground.has_secret(&place)? {
                let folder = folder_of(&installation, Owner::Provider)?;
                self.make_secret(&folder, provider_secret::ENCRYPTION_KEY, KEY_BYTES)?;
            }
            return Ok(self.kept.write_installed(&kept)?);
        }
        for service in services_of(&installation) {
            self.manager.stop(&service.name)?;
        }
        self.kept.write_installed(&kept)?;
        Ok(self.ground.remove(&folders)?)
    }

    /// The folder of `place`.
    fn at(&self, place: ProviderPlace) -> Vec<Folder> {
        let path = self.layout.provider_place(place);
        let folders = provider_folders(&self.layout).into_iter();
        // The old one has the rights of the one in use, whose name it had.
        let known = if place == ProviderPlace::Old {
            ProviderPlace::Current
        } else {
            place
        };
        let known = self.layout.provider_place(known);
        let found = folders.filter(|folder| folder.path == known);
        found
            .map(|folder| Folder {
                path: path.clone(),
                ..folder
            })
            .collect()
    }

    fn empty(&self, folders: &[Folder]) -> Result<(), Refusal> {
        self.ground.remove(folders)?;
        Ok(self.ground.make(folders)?)
    }

    fn exchange(&self) -> Vec<Folder> {
        let path = self.layout.exchange(Owner::Provider);
        let folders = provider_folders(&self.layout).into_iter();
        folders.filter(|folder| folder.path == path).collect()
    }

    /// Operation 11. The service has to be stopped, and no process of its account may run: each one is in one
    /// of its services, which the service manager ends whole.
    pub(crate) fn renew_provider(&self, installed: &Installed, task: TaskIdentifier) -> Result<(), Refusal> {
        if !installed.provider {
            return Err(Refusal::Unknown);
        }
        let services = services_of(&self.installation(installed)?);
        for service in &services {
            let phase = self.manager.status(&service.name)?.phase;
            if !matches!(phase, Phase::Stopped | Phase::Failed) {
                return Err(Refusal::ProviderRuns);
            }
        }
        let used = self
            .ground
            .bytes_in(&self.layout.provider_place(ProviderPlace::Current))?;
        let free = self.computer.free_bytes();
        if let Some(free) = free.filter(|free| *free < used.saturating_mul(2).saturating_add(MARGIN)) {
            return Err(Refusal::Space(free));
        }
        let mut renewal = Renewal {
            version: Version,
            task: task.to_string(),
            committed: false,
        };
        let copied = self.copy(&mut renewal, &services);
        // A write that failed may be on the disk all the same: the disk says how far it came.
        let is_done = self.kept.renewal()?.is_some_and(|renewal| renewal.committed);
        self.settle_provider()?;
        if is_done { Ok(()) } else { copied }
    }

    /// The steps before the commit, and the commit.
    fn copy(&self, renewal: &mut Renewal, services: &[Service]) -> Result<(), Refusal> {
        self.kept.write_renewal(renewal)?;
        self.empty(&[self.exchange(), self.at(ProviderPlace::New)].concat())?;
        for command in services.iter().filter(|service| service.role == Role::Command) {
            self.manager.run(&command.name)?;
        }
        let path = |place| self.layout.provider_place(place);
        self.ground
            .rename(&path(ProviderPlace::Current), &path(ProviderPlace::Old))?;
        self.ground
            .rename(&path(ProviderPlace::New), &path(ProviderPlace::Current))?;
        let service = services.iter().find(|service| service.role == Role::Module);
        let service = service.ok_or(Refusal::Unknown)?;
        self.manager.start(&service.name)?;
        self.wait_for(&service.hosted)?;
        renewal.committed = true;
        Ok(self.kept.write_renewal(renewal)?)
    }

    fn wait_for(&self, service: &Hosted) -> Result<(), Refusal> {
        let end = Deadline::after(LONGEST_START);
        while !self.manager.is_ready(service) {
            let phase = self.manager.status(&service.service)?.phase;
            if phase == Phase::Failed || end.remaining().is_none() {
                return Err(Refusal::ProviderSilent);
            }
            std::thread::sleep(LOOK);
        }
        Ok(())
    }

    /// Finish the renewal that was left, or undo it. Without one, nothing.
    pub(crate) fn settle_provider(&self) -> Result<(), Refusal> {
        let Some(renewal) = self.kept.renewal()? else {
            return Ok(());
        };
        let (current, old) = (ProviderPlace::Current, ProviderPlace::Old);
        let path = |place| self.layout.provider_place(place);
        if !renewal.committed {
            for service in services_of(&self.installation(&self.kept.installed()?.ok_or(Refusal::NotInstalled)?)?) {
                self.manager.stop(&service.name)?;
            }
            if self.ground.has_folder(&path(old))? {
                self.ground.remove(&self.at(current))?;
                self.ground.rename(&path(old), &path(current))?;
            }
        }
        self.ground.remove(&self.at(old))?;
        self.empty(&[self.exchange(), self.at(ProviderPlace::New)].concat())?;
        Ok(self.kept.remove_renewal()?)
    }
}
