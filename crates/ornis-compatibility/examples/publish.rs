//! Writes the two files of the compatibility table attached to a release of `ornis` (CMP-7.1),
//! with `ornis_compatibility::publish`. The release workflow runs it as
//! `cargo run --example publish -- <table> <version> <directory>`: it reads the table at
//! `<table>` (`compatibility/table.json`) and writes `ornis-<version>-compatibility.json` and
//! `ornis-<version>-compatibility.md` into `<directory>`.
#![forbid(unsafe_code)]

use ornis_compatibility::{SourceTable, publish};
use ornis_findings::Version;
use std::path::{Path, PathBuf};

/// Why the files could not be written, printed by the runtime of `main` for the workflow log:
/// the arguments are not `<table> <version> <directory>`, a file could not be read or written,
/// or the table is not valid (CMP-1.2, CMP-1.3, CMP-7.2) or has an unknown field (CMP-7.4).
type Failure = Box<dyn std::fmt::Debug>;

/// The failure of arguments that are not `<table> <version> <directory>`.
fn invalid_arguments() -> Failure {
    Box::new(std::io::Error::from(std::io::ErrorKind::InvalidInput))
}

/// A failure of its cause.
fn failure(cause: impl std::fmt::Debug + 'static) -> Failure {
    Box::new(cause)
}

/// The three arguments: the table, the version of `ornis` and the output directory.
fn arguments() -> Result<(PathBuf, Version, PathBuf), Failure> {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(table), Some(version), Some(directory), None) =
        (arguments.next(), arguments.next(), arguments.next(), arguments.next())
    else {
        return Err(invalid_arguments());
    };
    let version = version
        .to_str()
        .and_then(Version::parse)
        .ok_or_else(invalid_arguments)?;
    Ok((PathBuf::from(table), version, PathBuf::from(directory)))
}

/// Reads the table and writes its two files into the directory.
fn write_publication(table: &Path, version: &Version, directory: &Path) -> Result<(), Failure> {
    let bytes = std::fs::read(table).map_err(failure)?;
    let table = SourceTable::read(&bytes).map_err(failure)?;
    let publication = publish(&table, version).map_err(failure)?;
    std::fs::write(directory.join(&publication.json_name), publication.json).map_err(failure)?;
    std::fs::write(directory.join(&publication.page_name), publication.page).map_err(failure)
}

fn main() -> Result<(), Failure> {
    let (table, version, directory) = arguments()?;
    write_publication(&table, &version, &directory)
}
