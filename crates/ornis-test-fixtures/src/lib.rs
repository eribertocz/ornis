//! Invented module releases under C6 1.0, for the tests of the delivery check (ENG-2.3).
//!
//! [`Release`] builds, in memory, every release file of an invented module that meets C6 1.0:
//! the archives of the four required platforms, a CycloneDX 1.5 bill of materials per archive,
//! the release sheet made from a published example, the checksums file and, on request, the
//! OCI image layout archive of a Linux platform. Each `with_` or `without_` method breaks one
//! rule, so that a test states its case in one line. The same builder gives byte-identical
//! files on every platform: archives hold fixed times, owners and modes.
//!
//! This crate is a dev-dependency only: no crate of the workspace links it into a program.
#![forbid(unsafe_code)]

mod archive;
mod bill;
mod build;
mod changes;
mod checksums;
mod error;
mod files;
mod image;
mod platform;
mod pointer;
mod release;
mod sheet;

pub use error::FixtureError;
pub use files::ReleaseFiles;
pub use platform::Platform;
pub use release::Release;

/// The name of the licence of the module at the root of every archive.
pub const LICENSE_FILE: &str = "LICENSE";

/// The name of the notices of the third-party components at the root of every archive.
pub const NOTICES_FILE: &str = "NOTICES";
