//! The arguments of `ornis-delivery` (DLV-14.2, DLV-14.5, DLV-14.16), parsed with the standard
//! library: `check <directory>` or `check --release <module> <version>`, and `--report <file>`;
//! or `--version`.

use ornis_findings::{Deliverer, Version};
use std::path::PathBuf;

/// The synopsis written to standard error when the arguments are not valid: no sentence, only
/// the forms of the command.
pub const SYNOPSIS: &str = "ornis-delivery check <directory> [--report <file>]\n\
                            ornis-delivery check --release <module> <version> [--report <file>]\n\
                            ornis-delivery --version\n";

/// Where the release files come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// The release files of a local directory.
    Directory(PathBuf),
    /// The files of a published release of a module, or of `ornis` (DLV-14.16), downloaded first.
    Release(Deliverer, Version),
}

/// One run of `ornis-delivery check`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    /// Where the release files come from.
    pub source: Source,
    /// The file of the JSON report, when one is asked for.
    pub report: Option<PathBuf>,
}

/// What the arguments ask for: a check, or the version of the program (DLV-14.16).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
    /// `check`.
    Check(Command),
    /// `--version`.
    Version,
}

/// The arguments do not form a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidArguments;

/// The module of its lower-case name, or `ornis` (DLV-3.6, DLV-14.16).
fn module(name: &str) -> Result<Deliverer, InvalidArguments> {
    Deliverer::parse(name).ok_or(InvalidArguments)
}

/// What the arguments ask for, without the name of the program: `--version` alone, or a check.
pub fn parse_invocation(arguments: impl IntoIterator<Item = String>) -> Result<Invocation, InvalidArguments> {
    let mut arguments = arguments.into_iter();
    match arguments.next().as_deref() {
        Some("--version") if arguments.next().is_none() => Ok(Invocation::Version),
        Some("check") => check(arguments).map(Invocation::Check),
        _ => Err(InvalidArguments),
    }
}

/// The check of the arguments, without the name of the program.
pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Command, InvalidArguments> {
    match parse_invocation(arguments)? {
        Invocation::Check(command) => Ok(command),
        Invocation::Version => Err(InvalidArguments),
    }
}

/// The check of the arguments that follow `check`.
fn check(mut arguments: impl Iterator<Item = String>) -> Result<Command, InvalidArguments> {
    let mut source = None;
    let mut report = None;
    while let Some(argument) = arguments.next() {
        let next = match argument.as_str() {
            "--report" if report.is_none() => {
                report = Some(PathBuf::from(arguments.next().ok_or(InvalidArguments)?));
                continue;
            }
            "--release" => {
                let name = arguments.next().ok_or(InvalidArguments)?;
                let version = arguments.next().ok_or(InvalidArguments)?;
                Source::Release(module(&name)?, Version::parse(&version).ok_or(InvalidArguments)?)
            }
            directory if !directory.starts_with("--") => Source::Directory(PathBuf::from(directory)),
            _ => return Err(InvalidArguments),
        };
        if source.replace(next).is_some() {
            return Err(InvalidArguments);
        }
    }
    Ok(Command {
        source: source.ok_or(InvalidArguments)?,
        report,
    })
}
