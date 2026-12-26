//! The office door as `ornis` uses it, with the rights of its own account: the updater, the services
//! and the configurations of the modules (PRC-2.5, PRC-5.9).

use crate::service_watch::Services;
use crate::updater_call::{Action, Operation, UpdaterError, ask};
use ornis_findings::Module;
use ornis_local_call::Caller;
use ornis_module::{BindingError, Installation, Layout, Owner, ServiceName, System, Values, configuration_of};
use ornis_random::TaskIdentifier;
use ornis_services::SystemError;
use std::path::Path;
use std::sync::Arc;

/// The office door of this computer.
#[derive(Clone)]
pub struct Office {
    /// The services.
    pub services: Services,
    /// The way to the updater.
    pub updater: Arc<dyn Caller>,
}

/// Why something of the office door was not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfficeError {
    /// The updater did not do it.
    Updater(UpdaterError),
    /// The system did not do it.
    System(SystemError),
    /// The sheet of the module cannot take these values.
    Binding(BindingError),
}

impl From<SystemError> for OfficeError {
    fn from(error: SystemError) -> Self {
        Self::System(error)
    }
}

impl From<std::io::Error> for OfficeError {
    fn from(error: std::io::Error) -> Self {
        Self::System(error.into())
    }
}

/// Whether the updater has an operation that is not settled (PRC-5.5). Its folder is closed: `ornis` may
/// only know that the file is there, and one of which it cannot know it counts as there.
pub fn is_unsettled(layout: &Layout) -> bool {
    let journal = layout.updater().join("journal.json");
    let found = std::fs::symlink_metadata(journal);
    !found.is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}

impl Office {
    /// The folders.
    pub const fn layout(&self) -> &Layout {
        &self.services.layout
    }

    /// Start, stop or restart a service: on Linux the updater does it, and on Windows `ornis` has that
    /// right over each of its services (PRC-2.5).
    pub fn act(&self, task: TaskIdentifier, service: &ServiceName, action: Action) -> Result<(), OfficeError> {
        if self.layout().system() == System::Linux {
            let service = service.to_string();
            let operation = Operation::Service { service, action };
            return ask(self.updater.as_ref(), task, &operation).map_err(OfficeError::Updater);
        }
        if action == Action::Reload {
            return Ok(self.services.manager.reload(service)?);
        }
        if matches!(action, Action::Stop | Action::Restart) {
            self.services.manager.stop(service)?;
        }
        if matches!(action, Action::Start | Action::Restart) {
            self.services.manager.start(service)?;
        }
        Ok(())
    }

    /// Write the configuration of `module`, only with the keys of its sheet (DLV-6.6). A module without
    /// a configuration has nothing to write.
    pub fn configure(&self, installation: &Installation, module: Module, values: &Values) -> Result<(), OfficeError> {
        let text = configuration_of(installation, module, values).map_err(OfficeError::Binding)?;
        let file = self.layout().configuration_file(Owner::Module(module));
        text.map_or(Ok(()), |text| Ok(replace_shared(&file, text.as_bytes())?))
    }
}

/// Replace `path` by `bytes` in one step. The group of its folder, that of the module, reads it on
/// Linux; on Windows it takes the rights of its folder.
pub(crate) fn replace_shared(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let new = path.with_extension("new");
    if let Err(error) = std::fs::remove_file(&new)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        return Err(error);
    }
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&new)?;
    file.write_all(bytes)?;
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o640))?;
    file.sync_all()?;
    std::fs::rename(&new, path)?;
    if cfg!(unix)
        && let Some(folder) = path.parent()
    {
        std::fs::File::open(folder)?.sync_all()?;
    }
    Ok(())
}
