//! The interface of the programs of the rows (PRC-5.1): the versioned folders and the stable path.

use crate::error::SystemError;
use ornis_findings::Version;
use ornis_module::{Installation, Owner};
use ornis_release_sheet::ReleaseSheet;
use std::path::PathBuf;

/// The files of one owner of a row, already verified, in a folder that only the system writes.
#[derive(Clone, Debug)]
pub struct Part {
    /// Whose programs they are.
    pub owner: Owner,
    /// Its archive for this platform.
    pub archive: PathBuf,
    /// Its release sheet.
    pub sheet: ReleaseSheet,
    /// The bytes of the sheet, kept beside the programs.
    pub sheet_bytes: Vec<u8>,
}

/// The files of one row, already verified, in a folder that only the system writes.
#[derive(Clone, Debug, Default)]
pub struct RowFiles {
    /// The exact bytes of its table, which everybody may read beside the programs.
    pub table: Vec<u8>,
    /// The files of `ornis` and of each module.
    pub parts: Vec<Part>,
    /// The program of the bundled provider, when the row brings it (IDP-4.3).
    pub provider: Option<PathBuf>,
}

/// The programs in the computer. Only the system writes them.
pub trait Rows: Send + Sync {
    /// Put the programs and the table of `files` in the folder of `row`, whole and on the disk when it returns. What
    /// an earlier try left there is deleted first.
    fn unpack(&self, row: &Version, files: &RowFiles) -> Result<(), SystemError>;

    /// Write beside the programs of `row` what the service host reads of each service.
    fn describe(&self, row: &Version, installation: &Installation) -> Result<(), SystemError>;

    /// Let the stable path lead to `row`, in one step.
    fn switch(&self, row: &Version) -> Result<(), SystemError>;

    /// The sheets of the modules of `row`, as they were installed.
    fn sheets(&self, row: &Version) -> Result<Vec<ReleaseSheet>, SystemError>;

    /// Whether `row` brings the program of the bundled provider (IDP-4.2).
    fn has_provider(&self, row: &Version) -> bool;

    /// Let everybody of this computer read the `host` of the console, for the icon (PRC-3.1), in a file beside the programs;
    /// without one, delete it.
    fn publish_console(&self, host: Option<&str>) -> Result<(), SystemError>;

    /// Delete the programs of every row and the stable path. A program that runs and that the system
    /// does not let go is deleted at the next start of the computer.
    fn remove_all(&self) -> Result<(), SystemError>;
}
