//! What a restore takes from the rest of this computer.

use crate::backup::{Ask, BackupDoors, HelperError, Paused, Plan};
use crate::identity::PeopleService;
use crate::network::address::Address;
use crate::rotation::ProviderKeys;
use crate::updater_call::Action;
use ornis_configuration::Configuration;
use ornis_durable::Disk;
use ornis_local_call::Caller;
use ornis_module::{Installation, ServiceName};
use ornis_random::TaskIdentifier;
use ornis_task::{Engine, Failure};
use std::sync::Arc;

/// The people and their provider, read again once their files are those of the backup.
pub struct Reopened {
    /// The people.
    pub people: Arc<PeopleService>,
    /// The provider, and the secrets of its clients.
    pub keys: Arc<ProviderKeys>,
}

/// Read the people of this configuration again, whose tasks this engine runs; `None` without the bundled provider or when
/// they cannot be read.
pub type Reopen = Arc<dyn Fn(&Configuration, &Engine) -> Option<Reopened> + Send + Sync>;

/// Copy the head of the record outside of the computer now (BKP-5.2), as this configuration says.
pub type CopyOutside = Arc<dyn Fn(&Configuration) + Send + Sync>;

/// What a restore takes from the rest of this computer.
#[derive(Clone)]
pub struct RestoreDoors {
    /// The modules, the backup helper, the updater and the backups.
    pub backups: BackupDoors,
    /// The way to the issuing helper.
    pub issuing: Arc<dyn Caller>,
    /// The folder of the configuration.
    pub configuration: Arc<dyn Disk>,
    /// The state folder.
    pub state: Arc<dyn Disk>,
    /// What reads the people again.
    pub reopen: Reopen,
    /// The outside copy of the seals.
    pub copy_outside: CopyOutside,
}

/// The failure of something that a person cannot correct.
pub(super) const FAILED: Failure = Failure::Disk(ornis_durable::DiskError::Refused);

pub(super) fn failed<E>(_: E) -> Failure {
    FAILED
}

impl RestoreDoors {
    /// Ask the helper for `operation`, which has no stream.
    pub(super) fn ask(&self, task: TaskIdentifier, operation: &Ask) -> Result<(), Failure> {
        self.backups.ask(task, operation).map(drop).map_err(failed)
    }

    /// The same, when the helper may say that it does not know the file any more: whether it does.
    pub(super) fn is_known(asked: &Result<impl Sized, HelperError>) -> bool {
        let is_unknown = |reason: &Option<String>| reason.as_deref() == Some("not-checked");
        !matches!(asked, Err(HelperError::Refused(answer)) if is_unknown(&answer.reason))
    }

    /// The installed row.
    pub(super) fn installation(&self) -> Result<Installation, Failure> {
        (self.backups.installation)().ok_or(FAILED)
    }

    /// The services of the modules, in the order in which they start.
    pub(super) fn services(&self) -> Result<Vec<Paused>, Failure> {
        Ok(Plan::services_of(&self.installation()?))
    }

    /// The configuration as its folder has it now.
    pub(super) fn configuration(&self) -> Result<Configuration, Failure> {
        Configuration::of_folder(self.configuration.as_ref()).map_err(failed)
    }

    /// The address with a local authority of the configuration as it is now.
    pub(super) fn address(&self) -> Result<Option<Address>, Failure> {
        Ok(Address::of(&self.configuration()?))
    }

    /// Stop `service`, unless it has ended.
    pub(super) fn stop(&self, task: TaskIdentifier, service: &ServiceName) -> Result<(), Failure> {
        if self.backups.office.services.manager.has_ended(service).unwrap_or(false) {
            return Ok(());
        }
        self.backups.office.act(task, service, Action::Stop).map_err(failed)
    }

    /// Let no held service start any more.
    pub(super) fn end_permission(&self, task: TaskIdentifier) -> Result<(), Failure> {
        self.backups.permit(task, Vec::new()).map_err(failed)
    }
}
