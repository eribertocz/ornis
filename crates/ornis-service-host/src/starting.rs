//! Whether the service may start (PRC-7.3, PRC-7.8, PRC-5.5).

use ornis_durable::{DiskError, DocumentError};
use ornis_module::{Hold, Hosted, may_start};
use ornis_services::read_foreign;
use std::io::ErrorKind;
use std::path::Path;

/// The hold or the permission of `path`. `ornis` writes the hold, and this may run with the rights of
/// the system: whatever is there, reading it never waits and never follows a link.
fn read(path: &Path) -> Result<Option<Hold>, DocumentError> {
    let bytes = read_foreign(path).map_err(|error| DocumentError::Disk(DiskError::from(error)))?;
    let hold = bytes.map(|bytes| serde_json::from_slice(&bytes));
    hold.transpose().map_err(|_| DocumentError::Format)
}

/// Whether nothing at all has the name `path`. A file that this account may not see counts as one.
fn is_absent(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_err_and(|error| error.kind() == ErrorKind::NotFound)
}

/// Whether `service` may start now. One that no task holds always may.
pub fn may_start_now(service: &Hosted) -> bool {
    let Some(name) = &service.held_as else {
        return true;
    };
    is_absent(&service.unsettled) && may_start(name, &read(&service.hold), &read(&service.permission))
}
