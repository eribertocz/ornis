//! Checks every row of the compatibility table that is not withdrawn against the published release sheets (CMP-2.5), with
//! `ornis_compatibility::published_findings`. The workflow runs it as `cargo run --example check -- <table> <directory>`,
//! where `<directory>` has each sheet under the name of its release file, as `scripts/watch/sheets.py` leaves them. It
//! prints one line for each finding, and fails when there is one.
#![forbid(unsafe_code)]

use ornis_compatibility::{SourceTable, published_findings};
use ornis_findings::{Deliverer, Module, Version};
use ornis_release_files::{FileKind, NamedFile};
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Print the findings of every row, and say how many there are.
fn check(table: &Path, directory: &Path) -> Result<usize, Error> {
    let table = SourceTable::read(&std::fs::read(table)?);
    let table = table.map_err(|error| Error::new(ErrorKind::InvalidData, format!("{error:?}")))?;
    let published = |module: Module, version: &Version| {
        let name = NamedFile::new(Deliverer::Module(module), version.clone(), FileKind::ReleaseSheet).name();
        std::fs::read(directory.join(name)).ok()
    };
    let (mut output, mut count) = (std::io::stdout(), 0);
    for row in table.table().rows() {
        for finding in published_findings(row, &published) {
            writeln!(output, "{}: {finding}", row.ornis.as_str())?;
            count += 1;
        }
    }
    Ok(count)
}

fn main() -> Result<ExitCode, Error> {
    let mut arguments = std::env::args_os().skip(1).map(PathBuf::from);
    let (Some(table), Some(directory), None) = (arguments.next(), arguments.next(), arguments.next()) else {
        return Err(ErrorKind::InvalidInput.into());
    };
    let is_right = check(&table, &directory)? == 0;
    Ok(if is_right { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
