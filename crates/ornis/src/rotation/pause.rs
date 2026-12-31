//! The modules while their keys change (EXP-2.3): they stop as in a backup, and what a cut leaves stopped starts again.

use crate::backup::{BackupDoors, Paused};
use crate::identity::ProviderRun;
use ornis_key_rotation::{Done, KeyError, Pause};
use ornis_random::TaskIdentifier;
use ornis_task::Failure;
use std::sync::Arc;

/// The modules of the installation. Its copies are the same.
#[derive(Clone)]
pub struct ModulesPause {
    /// What stops and starts them.
    pub doors: BackupDoors,
    /// Their services, in the order in which they start.
    pub services: Vec<Paused>,
    /// The bundled provider, when nothing else starts it with its new certificate.
    pub provider: Option<Arc<ProviderRun>>,
}

/// The error of `failure`, with its text when it has one.
pub(super) fn of_failure(failure: Failure) -> KeyError {
    match failure {
        Failure::Error(error) => KeyError(Some(error)),
        Failure::NoRoom { .. } | Failure::Disk(_) => KeyError::default(),
    }
}

impl Pause for ModulesPause {
    fn services(&self) -> Vec<String> {
        self.services.iter().map(|service| service.module.clone()).collect()
    }

    fn begin(&self, task: TaskIdentifier) -> Done {
        self.doors.pause(task, &self.services).map_err(of_failure)
    }

    fn end(&self, task: TaskIdentifier) -> Done {
        if let Some(provider) = &self.provider {
            provider.restart(task, false).map_err(|_| KeyError::default())?;
        }
        self.doors.start_paused();
        Ok(())
    }
}
