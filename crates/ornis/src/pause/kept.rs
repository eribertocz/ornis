//! `pause.json`: the pause of now. Every service reads it before it starts (PRC-3.2), so it says nothing of who paused.

use ornis_durable::{Disk, DiskError, DocumentError, FileName, read_document, replace_document};
use ornis_module::Pause;

/// The file, in the state folder. It is in no backup.
pub const PAUSE_FILE: &str = "pause.json";

fn file() -> Result<FileName, DiskError> {
    FileName::new(PAUSE_FILE).ok_or(DiskError::Refused)
}

/// The pause that the state folder `disk` has; `None` when nobody paused.
pub fn paused(disk: &dyn Disk) -> Result<Option<Pause>, DocumentError> {
    read_document(disk, &file()?)
}

/// Write `pause`, or with `None` end it: on the disk when it returns.
pub(super) fn keep(disk: &dyn Disk, pause: Option<&Pause>) -> Result<(), DiskError> {
    let Some(pause) = pause else {
        return disk.remove(&file()?);
    };
    replace_document(disk, &file()?, pause).map_err(|error| match error {
        DocumentError::Disk(error) => error,
        DocumentError::Format => DiskError::Refused,
    })
}
