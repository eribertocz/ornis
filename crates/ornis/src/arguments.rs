//! The command line (PRC-7.5).

use std::ffi::OsString;
use std::path::PathBuf;

/// What standard error shows for wrong arguments: the command lines, which are no sentence of a
/// language.
pub const USAGE: &str =
    "ornis run --configuration <folder> --state <folder>\nornis --version\nornis allow-new-recovery-key\n";

/// What the arguments ask for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// `run`: start and go on until the stop signal.
    Run(Folders),
    /// `allow-new-recovery-key`: an administrator of the computer allows one new recovery key (BKP-2.11).
    AllowNewRecoveryKey,
    /// `--version`.
    Version,
}

/// The two folders of `run`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    /// The folder of `ornis.toml`.
    pub configuration: PathBuf,
    /// The state folder (PRC-7.4).
    pub state: PathBuf,
}

/// The command of `arguments`, without the name of the program, or `None` when they are wrong:
/// both folders are mandatory, each given once, in any order.
pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Option<Command> {
    let mut arguments = arguments.into_iter();
    let first = arguments.next()?;
    if first == "--version" {
        return arguments.next().is_none().then_some(Command::Version);
    }
    if first == "allow-new-recovery-key" {
        return arguments.next().is_none().then_some(Command::AllowNewRecoveryKey);
    }
    if first != "run" {
        return None;
    }
    let (mut configuration, mut state) = (None, None);
    while let Some(name) = arguments.next() {
        let folder = match name.to_str()? {
            "--configuration" => &mut configuration,
            "--state" => &mut state,
            _ => return None,
        };
        let value = arguments.next().filter(|value| !value.is_empty())?;
        if folder.replace(PathBuf::from(value)).is_some() {
            return None;
        }
    }
    Some(Command::Run(Folders {
        configuration: configuration?,
        state: state?,
    }))
}
