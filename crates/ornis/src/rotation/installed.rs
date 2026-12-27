//! The rotations of this computer, made from its configuration and its doors.

use super::clients::ProviderKeys;
use super::running::Rotations;
use crate::backup::Backups;
use crate::domain::OwnDomain;
use crate::network::address::Address;
use crate::run::Parts;
use ornis_configuration::Configuration;
use std::sync::Arc;

/// The rotations of `configuration`, over the doors of its `backups` and its `domain`; `None` without the office door.
pub fn rotations_of(
    configuration: &Configuration,
    parts: &Parts,
    (backups, domain): (Option<&Backups>, Option<&OwnDomain>),
    provider: Option<Arc<ProviderKeys>>,
) -> Option<Rotations> {
    let domain = domain?;
    Some(Rotations {
        backups: backups?.doors.clone(),
        issuing: parts.network.as_ref()?.issuing.clone(),
        address: Address::of(configuration),
        permission: domain.permission.clone(),
        is_public: domain.is_public,
        provider,
    })
}
