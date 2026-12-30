//! Whether the service may start (PRC-7.3, PRC-7.8, PRC-3.2, PRC-5.5).

use ornis_durable::{DiskError, DocumentError};
use ornis_module::{Hold, Hosted, may_start};
use ornis_services::{FOREIGN_LIMIT, read_foreign};
use serde::de::DeserializeOwned;
use std::io::ErrorKind;
use std::path::Path;

/// The hold, the permission or the pause of `path`. `ornis` writes the first and the last, and this may run with the
/// rights of the system: whatever is there, reading it never waits and never follows a link.
fn read<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, DocumentError> {
    let bytes = read_foreign(path, FOREIGN_LIMIT).map_err(|error| DocumentError::Disk(DiskError::from(error)))?;
    let document = bytes.map(|bytes| serde_json::from_slice(&bytes));
    document.transpose().map_err(|_| DocumentError::Format)
}

/// Whether nothing at all has the name `path`. A file that this account may not see counts as one.
fn is_absent(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

/// Whether `service` may start now. One that no task holds and that is not paused always may. A permission counts only when the
/// updater `has_settled` since the computer started: one that a power cut left, and that the updater could
/// not delete, is of an earlier start (PRC-7.8).
pub fn may_start_now(service: &Hosted, has_settled: bool) -> bool {
    let Some(name) = &service.held_as else {
        return true;
    };
    let permission = if has_settled {
        read(&service.permission)
    } else {
        Ok(None)
    };
    // One that is off has no settings (IDP-4.2).
    let is_off = service
        .settings
        .as_ref()
        .is_some_and(|settings| is_absent(&settings.file));
    !is_off
        && is_absent(&service.unsettled)
        && may_start(name, &read::<Hold>(&service.hold), &permission, &read(&service.pause))
}
