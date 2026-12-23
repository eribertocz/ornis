//! The command line, which only the service manager writes.

use ornis_module::Hosted;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// What the arguments ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `run <file>`: run the service that the file describes.
    Run(PathBuf),
    /// `may-start <file>`: end with 0 when the service may start, and with 1 when it is held.
    MayStart(PathBuf),
    /// `ready <file>`: end once the service is ready.
    Ready(PathBuf),
}

/// The command of `arguments`, without the name of the program, or `None` when they are wrong.
pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Option<Command> {
    let mut arguments = arguments.into_iter();
    let (command, file) = (arguments.next()?, PathBuf::from(arguments.next()?));
    if arguments.next().is_some() {
        return None;
    }
    match command.to_str()? {
        "run" => Some(Command::Run(file)),
        "may-start" => Some(Command::MayStart(file)),
        "ready" => Some(Command::Ready(file)),
        _ => None,
    }
}

/// The service that `file` describes. The file is of the system, beside the programs.
pub fn read(file: &Path) -> std::io::Result<Hosted> {
    Ok(serde_json::from_slice(&std::fs::read(file)?)?)
}
