//! The interface of the service manager (PRC-2.1, PRC-2.5).

use crate::error::SystemError;
use ornis_module::{Hosted, Service, ServiceName};
use std::path::Path;

/// What a service is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// It is starting, or waits to start again, and is not ready yet.
    Starting,
    /// It runs. It is ready too, unless its probe has not ended with 0 for 2 minutes (PRC-2.6).
    Running,
    /// It does not run, because nobody started it, somebody stopped it or it is held.
    Stopped,
    /// It ended with a failure and its manager does not start it again.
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
    /// Make or replace `services`, each with its account and its rights, and let those that are not
    /// a command start with the computer. It starts none.
    fn install(&self, services: &[Service]) -> Result<(), SystemError>;

    /// Stop and remove `services` with their accounts. One that does not exist is already removed.
    fn remove(&self, services: &[Service]) -> Result<(), SystemError>;

    /// Ask for the start of a service, without waiting until it is ready.
    fn start(&self, name: &ServiceName) -> Result<(), SystemError>;

    /// Stop a service, and wait until it has ended.
    fn stop(&self, name: &ServiceName) -> Result<(), SystemError>;

    /// What a service is doing.
    fn status(&self, name: &ServiceName) -> Result<Status, SystemError>;

    /// The bytes of memory that a running service uses, when they are known (PRC-6.1).
    fn memory(&self, service: &Hosted) -> Option<u64>;

    /// Let `ornis` write in `folder`, besides its own, from its next start on (PRC-5.2, operation 8).
    /// It takes the place of the one that had the same `usage`, a plain word.
    fn allow_folder(&self, usage: &str, folder: &Path) -> Result<(), SystemError>;
}
