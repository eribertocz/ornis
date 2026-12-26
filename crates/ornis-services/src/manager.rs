//! The interface of the service manager (PRC-2.1, PRC-2.5).

use crate::error::SystemError;
use ornis_module::{Hosted, Service, ServiceName};
use std::path::Path;

/// What a service is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// It is starting, or waits to start again, and is not ready yet.
    Starting,
    /// It runs, also while it stops. It is ready too, unless its probe has not ended with 0 for 2 minutes (PRC-2.6).
    Running,
    /// It does not run, because nobody started it, somebody stopped it or it is held.
    Stopped,
    /// It ended with a failure. That of Windows may be about to start it again: see [`ServiceManager::has_ended`].
    Failed,
}

/// What the manager says of a service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    /// What it is doing.
    pub phase: Phase,
    /// The code with which its program last ended by itself, when it did.
    pub exit: Option<i32>,
}

/// The service manager of the system.
pub trait ServiceManager: Send + Sync {
    /// Say whether a name of `services` is that of an account, or of a service, that is not of an
    /// installation (PRC-5.4). It changes nothing.
    fn check(&self, services: &[Service]) -> Result<(), SystemError>;

    /// Make or replace `services`, each with its account and its rights, and let those that are not
    /// a command start with the computer. It starts none.
    fn install(&self, services: &[Service]) -> Result<(), SystemError>;

    /// Stop and remove `services` with their accounts. One that does not exist is already removed.
    fn remove(&self, services: &[Service]) -> Result<(), SystemError>;

    /// Prepare the end of `services`, that of the updater: its program is in the folder `programs`, which
    /// is deleted next. After a power cut the service manager deletes both alone, where it can.
    fn retire(&self, services: &[Service], programs: &Path) -> Result<(), SystemError>;

    /// Say whether the updater has settled since the computer started: only then a permission counts
    /// (PRC-7.8). The end of the computer, however it comes, says no.
    fn say_settled(&self, is_settled: bool) -> Result<(), SystemError>;

    /// Ask for the start of a service, without waiting until it is ready. One that runs already is no
    /// failure.
    fn start(&self, name: &ServiceName) -> Result<(), SystemError>;

    /// Run the service `name` of a command to its end, which its own limit of time brings when it never
    /// ends. One that ends with a failure is an error.
    fn run(&self, name: &ServiceName) -> Result<(), SystemError>;

    /// Whether `service` runs and its probe ended with 0 (PRC-2.4).
    fn is_ready(&self, service: &Hosted) -> bool {
        let runs = self
            .status(&service.service)
            .is_ok_and(|status| status.phase == Phase::Running);
        runs && (service.probe.is_none() || service.ready_mark().exists())
    }

    /// Tell a service that runs to read its certificate again, with the signal of DLV-6.6: no connection in progress
    /// ends. Windows has no such signal, and there it is [`std::io::ErrorKind::Unsupported`].
    fn reload(&self, name: &ServiceName) -> Result<(), SystemError>;

    /// Stop a service, and wait until it has ended.
    fn stop(&self, name: &ServiceName) -> Result<(), SystemError>;

    /// What a service is doing.
    fn status(&self, name: &ServiceName) -> Result<Status, SystemError>;

    /// Whether a service does not run, and its manager does not start it again by itself: what the service writes stays as
    /// it is until somebody starts it. It may take some seconds after a failure.
    fn has_ended(&self, name: &ServiceName) -> Result<bool, SystemError> {
        Ok(matches!(self.status(name)?.phase, Phase::Stopped | Phase::Failed))
    }

    /// The bytes of memory that a running service uses, when they are known (PRC-6.1).
    fn memory(&self, service: &Hosted) -> Option<u64>;

    /// Let `ornis` write in `folder`, besides its own, from its next start on (PRC-5.2, operation 8).
    /// It takes the place of the one that had the same `usage`, a plain word.
    fn allow_folder(&self, usage: &str, folder: &Path) -> Result<(), SystemError>;
}
