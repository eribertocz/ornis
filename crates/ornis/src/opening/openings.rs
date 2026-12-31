//! What the opening asks before it begins, and how it ended.

use super::steps::{Opening, running, services_of, steps_of};
use crate::backup::{BackupDoors, Paused};
use crate::network::checks::{Computer, Found, look};
use crate::network::owners_of;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_configuration::{Configuration, Devices};
use ornis_durable::{Disk, DiskError};
use ornis_findings::Code;
use ornis_local_call::Caller;
use ornis_module::Owner;
use ornis_names::Service;
use ornis_record::{Action, Actor, Target, TargetMember};
use ornis_task::{Assistant, Assistants, Engine, Failure, Parameters, TaskError};
use std::sync::Arc;
use std::time::Duration;

/// The identifier of the task.
pub const OPENING_TASK: &str = "open-to-devices";
/// How long it should take: Ornis stops for about a minute.
const EXPECTED: Duration = Duration::from_secs(2 * 60);
/// The parameter with the services that ran before.
const RAN: &str = "ran";
/// The parameter that says whether the file of the configuration said which devices use the installation.
const WRITTEN: &str = "written";

/// The failure of something that a person cannot correct.
pub(super) const FAILED: Failure = Failure::Disk(DiskError::Refused);

pub(super) fn failed<E>(_: E) -> Failure {
    FAILED
}

/// What the opening takes from the rest of this computer.
#[derive(Clone)]
pub struct OpeningDoors {
    /// The services, the updater, and what waits to start again.
    pub backups: BackupDoors,
    /// The way to the issuing helper.
    pub issuing: Arc<dyn Caller>,
    /// The folder of the configuration.
    pub configuration: Arc<dyn Disk>,
    /// What the checks of INS-5.2 read.
    pub computer: Arc<dyn Computer>,
}

/// Why an installation was not opened: only this computer reaches it, as before, unless the task says that it did not end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotOpened {
    /// Other devices use it already.
    Already,
    /// Something of it could not be read.
    Unreadable,
    /// The checks refused it, or a step failed.
    Task(TaskError),
}

impl NotOpened {
    /// What a person can correct, each with its code (INS-5.2).
    pub fn failures(&self) -> Vec<&Failure> {
        match self {
            Self::Task(TaskError::Refused(unmet)) => unmet.iter().collect(),
            Self::Task(TaskError::Undone(failure)) => vec![failure],
            _ => Vec::new(),
        }
    }
}

impl OpeningDoors {
    /// What the checks of INS-5.2 find for other devices, but the firewall, which only the opening itself asks. Nothing changes.
    pub fn found(&self) -> Result<Found, Failure> {
        let address = self.address(true)?;
        let office = &self.backups.office;
        let mut found = look(
            self.computer.as_ref(),
            &address,
            &office.layout().state(Owner::Ornis),
            None,
        );
        // Under a domain only what is installed has a name.
        let owners = owners_of(office);
        let installed = Service::ALL
            .into_iter()
            .filter(|service| owners.iter().any(|owner| owner == service.owner()));
        let installed: Vec<String> = installed.map(|service| address.host_of(service)).collect();
        found
            .unresolved
            .retain(|name| !address.has_domain || installed.contains(name));
        Ok(found)
    }

    /// What stops the opening before it begins.
    pub(super) fn unmet(&self) -> Result<Vec<Failure>, Failure> {
        let found = self.found()?;
        let public = ErrorMessage::new(ErrorKey::NETWORK_PUBLIC, Some(Code::NetworkPublic.as_str()));
        let public = found.is_public.then_some(public);
        let unresolved = found.unresolved.into_iter().map(|name| {
            let error = ErrorMessage::new(ErrorKey::NAME_UNRESOLVED, Some(Code::NameUnresolved.as_str()));
            error.with("name", name)
        });
        Ok(public.into_iter().chain(unresolved).map(Failure::Error).collect())
    }
}

/// Opens this installation. Its copies are the same.
#[derive(Clone)]
pub struct Openings {
    /// What it takes from the computer.
    pub doors: OpeningDoors,
}

impl Openings {
    /// Open it for `actor`, an administrator who confirmed it (ACS-3.5), with the tasks that `engine` runs. Nothing else of `ornis`
    /// may follow the installation meanwhile.
    pub fn open(&self, engine: &Engine, actor: Actor) -> Result<(), NotOpened> {
        let configuration = Configuration::of_folder(self.doors.configuration.as_ref());
        let configuration = configuration.map_err(|_| NotOpened::Unreadable)?;
        if configuration.installation.devices == Devices::OtherDevices {
            return Err(NotOpened::Already);
        }
        let assistant = self.begun().ok_or(NotOpened::Unreadable)?;
        let ran = engine.run(self, &assistant, actor).map(drop);
        self.doors.backups.start_paused();
        ran.map_err(NotOpened::Task)
    }

    /// Finish or undo the opening that a cut left.
    pub fn settle(&self, engine: &Engine) -> Result<(), NotOpened> {
        let settled = engine.recover(self).map(drop);
        self.doors.backups.start_paused();
        settled.map_err(NotOpened::Task)
    }

    fn begun(&self) -> Option<Assistant> {
        let services = services_of(&self.doors)?;
        let ran = running(&self.doors, &services);
        let was_written = self.doors.is_written().ok()?;
        Some(self.assistant(services, ran, was_written))
    }

    fn assistant(&self, services: Vec<Paused>, ran: Vec<String>, was_written: bool) -> Assistant {
        let parameters = [(RAN, ran.join(",")), (WRITTEN, was_written.to_string())];
        let steps = steps_of(Opening {
            doors: self.doors.clone(),
            services,
            ran,
            was_written,
        });
        let target = Target::new()
            .with(TargetMember::Old, Devices::ThisComputer.as_str())
            .with(TargetMember::New, Devices::OtherDevices.as_str());
        Assistant {
            identifier: OPENING_TASK,
            parameters: parameters.map(|(name, value)| (name.to_owned(), value)).into(),
            action: Action::ExposureChanged,
            target,
            finish_from: steps.len(),
            steps,
            room: Vec::new(),
            expected: EXPECTED,
        }
    }
}

impl Assistants for Openings {
    fn build(&self, identifier: &str, parameters: &Parameters) -> Option<Assistant> {
        if identifier != OPENING_TASK {
            return None;
        }
        let ran = parameters.get(RAN)?.split(',').filter(|name| !name.is_empty());
        let was_written = parameters.get(WRITTEN)?.parse().ok()?;
        Some(self.assistant(services_of(&self.doors)?, ran.map(str::to_owned).collect(), was_written))
    }
}
