//! Whether a service may start: the hold (PRC-7.3), the permission of the updater (PRC-7.8) and the pause (PRC-3.2).

use ornis_durable::{DocumentError, Version};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::SystemTime;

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

/// The document of `pause.json`: a pause lasts until an administrator ends it, whatever starts meanwhile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pause {
    version: Version<1>,
    /// Since when.
    #[serde(with = "ornis_clock::instant")]
    pub since: SystemTime,
    /// The services that it stops, each by its name `<module>`.
    pub services: BTreeSet<String>,
}

impl Pause {
    /// The pause of `services` since the instant `since`.
    pub const fn new(since: SystemTime, services: BTreeSet<String>) -> Self {
        Self {
            version: Version,
            since,
            services,
        }
    }
}

/// What reading one of the files gave: `None` when there is no such file.
type Read<T> = Result<Option<T>, DocumentError>;

/// Whether `service` may start. A hold that cannot be read holds every service, and a permission
/// counts only when it is of the same task: any doubt leaves the service stopped. A pause stops the service that no
/// task holds; only a task that opens it starts it meanwhile, and one that cannot be read is a pause of every service.
pub fn may_start(service: &str, hold: &Read<Hold>, permission: &Read<Hold>, pause: &Read<Pause>) -> bool {
    let is_paused = match pause {
        Ok(pause) => pause.as_ref().is_some_and(|pause| pause.services.contains(service)),
        Err(_) => true,
    };
    let hold = match hold {
        Ok(None) => return !is_paused,
        Ok(Some(hold)) => hold,
        Err(_) => return false,
    };
    if !hold.services.contains(service) {
        return !is_paused;
    }
    match permission {
        Ok(Some(permission)) => permission.task == hold.task && permission.services.contains(service),
        Ok(None) | Err(_) => false,
    }
}
