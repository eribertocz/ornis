//! The updater as the reader of the staged files.

use super::{ROW, TestVerifier, version};
use ornis_release_files::Platform;
use ornis_updater::{Refusal, RowSource, StagedRow, VerifiedRow};
use std::path::PathBuf;

pub use super::row::Staged;

/// The staged files as the updater reads them.
pub fn source(staged: &Staged, platform: Platform) -> StagedRow<'static> {
    StagedRow {
        given: staged.given(),
        copies: staged.0.join("copies"),
        version: version(ROW),
        platform,
        verifier: &TestVerifier,
        trust: PathBuf::new(),
    }
}

/// The row that the updater would install.
pub fn verified(staged: &Staged, platform: Platform) -> Result<VerifiedRow, Refusal> {
    source(staged, platform).verified()
}
