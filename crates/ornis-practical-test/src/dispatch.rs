//! From the arguments to the exit code (PRT-2.2, PRT-2.6): 0 on success, 1 on a failed step, 2 on
//! a wrong use.

use crate::arguments::{Invocation, parse_invocation, version_line};
use crate::candidate::CandidateName;
use crate::catalog::{Key, Message};
use crate::output::Output;
use ornis_names::InstallationName;
use std::io::Write;

/// Exit code of success.
pub const SUCCESS: u8 = 0;
/// Exit code of a failed step (PRT-2.2).
pub const FAILED: u8 = 1;
/// Exit code of a wrong use (PRT-2.2).
pub const WRONG_USE: u8 = 2;

/// What the program does once its arguments are understood.
pub trait Actions {
    /// Whether the program runs with administrator rights (PRT-2.6).
    fn is_administrator(&self) -> bool;
    /// `start`, with every step; the exit code.
    fn start(&mut self, installation: &InstallationName, candidate: CandidateName, output: &mut dyn Output) -> u8;
    /// `stop`; the exit code.
    fn stop(&mut self, output: &mut dyn Output) -> u8;
    /// `host <candidate>`, the Windows service program; the exit code.
    fn host(&mut self, candidate: CandidateName) -> u8;
}

/// Whether this is macOS, where `start` is not tried (PRT-2.6).
const MACOS: bool = cfg!(target_os = "macos");

/// Run the program on `arguments`, the program name left out.
pub fn dispatch<S: AsRef<str>>(
    arguments: &[S],
    actions: &mut dyn Actions,
    output: &mut dyn Output,
    version: &mut dyn Write,
) -> u8 {
    let Ok(invocation) = parse_invocation(arguments) else {
        output.line(&Message::new(Key::Usage));
        return WRONG_USE;
    };
    match invocation {
        Invocation::Version => {
            let written = version
                .write_all(version_line().as_bytes())
                .and_then(|()| version.flush());
            if written.is_ok() { SUCCESS } else { FAILED }
        }
        Invocation::Host { candidate } => actions.host(candidate),
        Invocation::Start {
            installation,
            candidate,
        } => {
            if MACOS {
                output.line(&Message::new(Key::Unsupported));
                return FAILED;
            }
            if !actions.is_administrator() {
                output.line(&Message::new(Key::Administrator));
                return FAILED;
            }
            actions.start(&installation, candidate, output)
        }
        Invocation::Stop => {
            if !actions.is_administrator() {
                output.line(&Message::new(Key::Administrator));
                return FAILED;
            }
            actions.stop(output)
        }
    }
}
