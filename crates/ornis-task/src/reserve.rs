//! The reserve (PRC-8.4): room kept in the state folder, so that a full disk never stops an undo.

use crate::engine::{Engine, not_begun};
use crate::failure::TaskError;
use crate::keeping::file;
use ornis_durable::DiskError;

/// The file of the reserve.
pub const RESERVE_FILE: &str = "reserve";
/// Its size when it is whole: 1 MiB, written in full.
pub const RESERVE_BYTES: usize = 1 << 20;

impl Engine {
    /// Make the reserve whole; a whole one is not written again. Its bytes are random, because a
    /// disk that compresses would keep no room for others (PRC-8.5). Without room, what was
    /// written of it is given back.
    pub(crate) fn make_reserve(&self) -> Result<(), TaskError> {
        let reserve = file(RESERVE_FILE)?;
        let size = RESERVE_BYTES as u64;
        if self.disk.files()?.contains(&(reserve.clone(), size)) {
            return Ok(());
        }
        let mut bytes = vec![0; RESERVE_BYTES];
        self.randomness.fill(&mut bytes).map_err(|_| TaskError::Randomness)?;
        let made = self.disk.write(&reserve, &bytes);
        if made.is_err() {
            let _given_back = self.disk.truncate(&reserve, 0);
        }
        made.map_err(not_begun)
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
