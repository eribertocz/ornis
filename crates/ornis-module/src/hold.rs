//! Whether a service may start: the hold (PRC-7.3) and the permission of the updater (PRC-7.8).

use ornis_durable::{DocumentError, Version};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The document of `hold.json` and that of `permission.json`: the services of a task, each by its
/// name `<module>`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    version: Version<1>,
    /// The identifier of the task.
    pub task: String,
    /// The services.
    pub services: BTreeSet<String>,
}

impl Hold {
    /// The document of `task` for `services`.
    pub const fn new(task: String, services: BTreeSet<String>) -> Self {
        Self {
            version: Version,
            task,
            services,
        }
    }
}

/// What reading one of the two files gave: `None` when there is no such file.
type Read = Result<Option<Hold>, DocumentError>;

/// Whether `service` may start. A hold that cannot be read holds every service, and a permission
/// counts only when it is of the same task: any doubt leaves the service stopped.
pub fn may_start(service: &str, hold: &Read, permission: &Read) -> bool {
    let hold = match hold {
        Ok(None) => return true,
        Ok(Some(hold)) => hold,
        Err(_) => return false,
    };
    if !hold.services.contains(service) {
        return true;
    }
    match permission {
        Ok(Some(permission)) => permission.task == hold.task && permission.services.contains(service),
        Ok(None) | Err(_) => false,
    }
}
