//! The synopsis of the program (PRT-2.2).

use crate::candidate::CandidateName;
use ornis_names::InstallationName;

/// What the program was asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Invocation {
    /// `start <installation> <candidate>`.
    Start {
        /// The installation name (NET-2.1).
        installation: InstallationName,
        /// The candidate to test.
        candidate: CandidateName,
    },
    /// `stop`.
    Stop,
    /// `--version`.
    Version,
    /// `host <candidate>`, the service program of PRT-2.7, on Windows only.
    Host {
        /// The candidate the service runs.
        candidate: CandidateName,
    },
}

/// A wrong use of the program (PRT-2.2): it prints `practical-test.usage` and exits 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongUse;

/// Whether the form `host` exists on this system (PRT-2.2).
const HOST_FORM: bool = cfg!(windows);

/// The invocation of the arguments, the program name left out.
pub fn parse_invocation<I, S>(arguments: I) -> Result<Invocation, WrongUse>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let arguments: Vec<S> = arguments.into_iter().collect();
    let words: Vec<&str> = arguments.iter().map(AsRef::as_ref).collect();
    match words.as_slice() {
        ["start", installation, candidate] => Ok(Invocation::Start {
            installation: InstallationName::parse(installation).map_err(|_| WrongUse)?,
            candidate: CandidateName::parse(candidate).ok_or(WrongUse)?,
        }),
        ["stop"] => Ok(Invocation::Stop),
        ["--version"] => Ok(Invocation::Version),
        ["host", candidate] if HOST_FORM => Ok(Invocation::Host {
            candidate: CandidateName::parse(candidate).ok_or(WrongUse)?,
        }),
        _ => Err(WrongUse),
    }
}

/// The line `--version` prints: `ornis-practical-test <version>` and a line end (PRT-2.2).
pub fn version_line() -> String {
    format!("ornis-practical-test {}\n", env!("CARGO_PKG_VERSION"))
}
