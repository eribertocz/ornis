//! The delivery check of C6 on the release files of one module release (`spec/delivery/check.md`,
//! DLV-14). The sheet is read first; then every rule group runs for the C6 version it declares,
//! each in a module of its own. Signatures are verified through the
//! [`ornis_sigstore::Verifier`] the caller gives, with the identity CMP-6 records for the module.
#![forbid(unsafe_code)]

mod archives;
mod check;
mod directory;
mod group;
mod images;
mod inventory;
mod listing;
mod sheet;
mod signatures;

pub use check::{Conclusion, check_directory, with_findings};
pub use directory::ReleaseDirectory;
pub use group::{Group, group_lines};
pub use inventory::LITERAL_SHEET_NAME;
pub use signatures::{SignedFiles, signature_findings, signer_policy};

use ornis_findings::{Code, Finding, ReleaseFileName, Rule};

/// `ORN_DLV_CHECK_INCOMPLETE` (DLV-14.7) naming a file the check could not read or download.
pub fn incomplete(file: ReleaseFileName) -> Finding {
    Finding::new(Code::CheckIncomplete, Rule::DLV_14_7, file)
}
