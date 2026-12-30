//! The office door as `ornis` uses it, with the rights of its own account: the updater, the services
//! and the configurations of the modules (PRC-2.5, PRC-5.9).

use crate::service_watch::Services;
use crate::updater_call::{Action, Operation, UpdaterError, ask};
use ornis_findings::Module;
use ornis_local_call::Caller;
use ornis_module::{
    BindingError, Configuration, Installation, Layout, NotMerged, Owner, ServiceName, System, Values, configuration_of,
    listening_of,
};
use ornis_random::TaskIdentifier;
use ornis_services::{FOREIGN_LIMIT, Phase, SharedFolder, SystemError};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// How often `ornis` looks at what a command does.
const LOOK: Duration = Duration::from_millis(500);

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
    /// The file that the module writes too is not one where they can be put: it was left as it is, and the check of the
    /// configuration says what is wrong with it (DLV-6.11).
    Shared(NotMerged),
    /// The module runs, and only one of both may write in that file at a time (DLV-6.11).
    Running,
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

    /// Run the command `service` of a module or of the provider to its end. It has no limit of time but its own.
    pub fn run(&self, task: TaskIdentifier, service: &ServiceName) -> Result<(), OfficeError> {
        self.act(task, service, Action::Start)?;
        loop {
            let status = self.services.manager.status(service)?;
            match status.phase {
                Phase::Starting | Phase::Running => std::thread::sleep(LOOK),
                Phase::Stopped if status.exit.is_none_or(|code| code == 0) => return Ok(()),
                Phase::Stopped | Phase::Failed => {
                    return Err(SystemError::Failed(std::io::ErrorKind::Other, None).into());
                }
            }
        }
    }

    /// Write the configuration of `module`, only with the keys of its sheet (DLV-6.6). A module without
    /// a configuration has nothing to write. In a file that the module writes too, only those keys change, while it is
    /// stopped (DLV-6.11).
    pub fn configure(&self, installation: &Installation, module: Module, values: &Values) -> Result<(), OfficeError> {
        let configuration = configuration_of(installation, module, values).map_err(OfficeError::Binding)?;
        let file = self.layout().configuration_file(Owner::Module(module));
        match configuration {
            Some(configuration) if configuration.is_shared() => {
                self.is_stopped(installation, Owner::Module(module))?;
                merge(&file, &configuration)
            }
            Some(configuration) => Ok(replace_shared(&file, configuration.whole().as_bytes())?),
            None => Ok(()),
        }
    }

    /// Let the service of `module` listen on `address` from its next start: that key changes alone, while it is stopped. A module
    /// that has no configuration yet, or no such key, has nothing to change.
    pub fn listen(&self, installation: &Installation, module: Module, address: &str) -> Result<(), OfficeError> {
        self.is_stopped(installation, Owner::Module(module))?;
        let file = self.layout().configuration_file(Owner::Module(module));
        let is_there = std::fs::symlink_metadata(&file).is_ok();
        let configuration = listening_of(installation, module, address).map_err(OfficeError::Binding)?;
        let Some(configuration) = configuration.filter(|_| is_there) else {
            return Ok(());
        };
        if configuration.is_shared() {
            return merge(&file, &configuration);
        }
        let text = std::fs::read_to_string(&file)?;
        match configuration.merged_into(&text).map_err(OfficeError::Shared)? {
            Some(changed) => Ok(replace_shared(&file, changed.as_bytes())?),
            None => Ok(()),
        }
    }

    /// Whether the service of `owner` and every command of it are stopped: not one that is ending, nor one that its manager
    /// starts again by itself. One that nobody installed yet is.
    fn is_stopped(&self, installation: &Installation, owner: Owner) -> Result<(), OfficeError> {
        let services = installation.services().into_iter();
        for service in services.filter(|service| service.owner == owner) {
            match self.services.manager.has_ended(&service.name) {
                Ok(true) | Err(SystemError::Unknown) => {}
                Ok(false) => return Err(OfficeError::Running),
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

/// Put the keys of `configuration` in `file`, which its module writes too: it may have put anything there, so no link is
/// followed, also one that comes meanwhile. A file that is not one of text, or not TOML, stays as it is.
fn merge(file: &Path, configuration: &Configuration) -> Result<(), OfficeError> {
    let wrong = || std::io::Error::from(std::io::ErrorKind::InvalidInput);
    let (folder, name) = file.parent().zip(file.file_name()).ok_or_else(wrong)?;
    let name = name.to_str().ok_or_else(wrong)?;
    let folder = SharedFolder::open(folder)?;
    let text = match folder.read(name, FOREIGN_LIMIT)? {
        Some(bytes) => {
            let text = String::from_utf8(bytes).map_err(|_| OfficeError::Shared(NotMerged::NotToml))?;
            let merged = configuration.merged_into(&text).map_err(OfficeError::Shared)?;
            let Some(merged) = merged else { return Ok(()) };
            merged
        }
        None => configuration.whole(),
    };
    if text.len() as u64 > FOREIGN_LIMIT {
        // It could not be read again.
        return Err(std::io::Error::from(std::io::ErrorKind::FileTooLarge).into());
    }
    Ok(folder.replace(name, text.as_bytes())?)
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
