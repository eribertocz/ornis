//! The reserve (PRC-8.4): room kept in the state folder, so that a full disk never stops an undo.

use crate::engine::Engine;
use crate::keeping::file;
use ornis_durable::DiskError;

/// The file of the reserve.
pub const RESERVE_FILE: &str = "reserve";
/// Its size when it is whole: 1 MiB, written in full.
pub const RESERVE_BYTES: usize = 1 << 20;

impl Engine {
    /// Make the reserve whole; a whole one is not written again. Without room, what was written
    /// of it is given back.
    pub(crate) fn make_reserve(&self) -> Result<(), DiskError> {
        let reserve = file(RESERVE_FILE)?;
        let size = RESERVE_BYTES as u64;
        if self.disk.files()?.contains(&(reserve.clone(), size)) {
            return Ok(());
        }
        let made = self.disk.write(&reserve, &vec![0; RESERVE_BYTES]);
        if made.is_err() {
            let _given_back = self.disk.truncate(&reserve, 0);
        }
        made
    }

    /// Do `write`; when it finds no room, empty the reserve and do it again.
    pub(crate) fn with_reserve(&self, mut write: impl FnMut() -> Result<(), DiskError>) -> Result<(), DiskError> {
        match write() {
            Err(DiskError::Full) => {
                self.disk
                    .truncate(&file(RESERVE_FILE)?, 0)
                    .map_err(|_| DiskError::Full)?;
                write()
            }
            other => other,
        }
    }
}
