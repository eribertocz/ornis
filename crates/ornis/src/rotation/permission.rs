//! The permission of an own domain in a rotation (NET-3.8, SEC-5.1): a person makes its new key in the DNS server, and the
//! issuing helper tries it before it takes the place of the one before.

use crate::domain::DomainPermission;
use crate::network::issuing_call::Permission;
use crate::rotation::pause::of_failure;
use ornis_key_rotation::{Changed, Done, KeyError};
use ornis_random::TaskIdentifier;

/// The key of the permission.
pub struct DomainKey {
    /// The way to its holder.
    pub door: DomainPermission,
    /// The new permission; none after a cut.
    pub given: Option<Permission>,
}

impl Changed for DomainKey {
    fn identifier(&self) -> &'static str {
        "domain-permission"
    }

    fn check(&self, _: TaskIdentifier) -> Vec<KeyError> {
        let unmet = self.given.as_ref().and_then(|given| self.door.unmet(given));
        unmet.into_iter().map(of_failure).collect()
    }

    fn change(&self, task: TaskIdentifier) -> Done {
        self.door.give(task, self.given.as_ref()).map_err(of_failure)
    }

    fn verify(&self, task: TaskIdentifier) -> Done {
        self.door.is_of(task).map_err(of_failure)
    }

    fn undo(&self, task: TaskIdentifier) -> Done {
        self.door.undo(task).map_err(of_failure)
    }

    /// The helper forgets the one before with the first value that the new one writes.
    fn forget(&self, _: TaskIdentifier) -> Done {
        Ok(())
    }
}
