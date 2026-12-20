//! The release files of the delivery contract C6: the platforms of DLV-2.2, the names of the
//! release files and programs (DLV-3) and the checksums file (DLV-4.1).
#![forbid(unsafe_code)]

mod checksums;
mod coverage;
mod digest;
mod name;
mod platform;
mod program;

pub use checksums::{ChecksumLine, ChecksumsFile, ChecksumsFormatError};
pub use coverage::check_checksums;
pub use digest::Sha256;
pub use name::{Classified, FileKind, FileNameError, NamedFile, classify};
pub use platform::{ImagePlatform, Platform, Requirement, System, missing_platform_findings};
pub use program::ProgramName;
