//! The Linux programs of a release (DLV-2.3): the versions of the GNU C library symbols an ELF
//! program needs, read with the library `object` [Maintainer, decision 43], and the finding when
//! one is newer than `GLIBC_2.34`, the oldest library of the reference systems. A statically
//! linked program needs none, and meets the rule.
#![forbid(unsafe_code)]

mod glibc;
mod needs;

pub use glibc::{GlibcVersion, glibc_findings};
pub use needs::{ProgramError, needed_glibc};
