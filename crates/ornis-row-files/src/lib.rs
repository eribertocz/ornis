//! The files of a row, verified offline before anything of them is installed (INS-1.3): the signature of each one, the
//! program of the bundled provider that the signed table names (IDP-4.3), and that the sheet, the checksums and the
//! archive of each release agree with each other and with the row.
//!
//! It needs no right: whoever has the right to install gives it a way to a copy of each file that nobody else may
//! replace (PRC-5.5), and installs only what comes back.
#![forbid(unsafe_code)]

mod error;
mod files;

pub use error::NotVerified;
pub use files::{Copying, FilesOfRow, VerifiedFiles, VerifiedPart};

/// The folder of the program of the bundled provider, beside those of `ornis` and of each module (INS-1.10).
pub const PROVIDER_FOLDER: &str = "provider";
