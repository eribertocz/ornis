//! The hold (PRC-7.3): the services that must not start while a task touches them.

use ornis_durable::Version;
use ornis_random::TaskIdentifier;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;

/// The file of the hold, which the units and the service host read.
pub const HOLD_FILE: &str = "hold.json";

/// The name of a service, such as `ceyx`: lower-case letters, digits and hyphens.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ServiceName(String);

impl ServiceName {
    /// The service `name`, or `None` when it is not a name of a service.
    pub fn new(name: &str) -> Option<Self> {
        let allowed = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        (!name.is_empty() && name.bytes().all(allowed)).then(|| Self(name.to_owned()))
    }
}

impl TryFrom<String> for ServiceName {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(&name).ok_or("not the name of a service")
    }
}

impl From<ServiceName> for String {
    fn from(name: ServiceName) -> Self {
        name.0
    }
}

impl fmt::Display for ServiceName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The document of `hold.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hold {
    version: Version<1>,
    task: String,
    services: BTreeSet<ServiceName>,
}

impl Hold {
    /// The hold of `services` by `task`.
    pub fn new(task: TaskIdentifier, services: BTreeSet<ServiceName>) -> Self {
        Self {
            version: Version,
            task: task.to_string(),
            services,
        }
    }
}
