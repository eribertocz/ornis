//! The program `ornis-delivery` (DLV-14.2, DLV-14.16): parses its arguments, then runs the check
//! or prints its version.
#![forbid(unsafe_code)]

use ornis_delivery::arguments::{Invocation, SYNOPSIS, parse_invocation};
use ornis_delivery::https::Https;
use ornis_delivery::run::{Context, download_directory, run, version_line};
use ornis_delivery::sigstore::verifier_of_this_program;
use ornis_delivery::transport::Transport;
use std::io::Write;
use std::process::ExitCode;

/// The transport of `--release`.
fn transport() -> Option<Box<dyn Transport>> {
    Https::new().map(|https| Box::new(https) as Box<dyn Transport>)
}

fn main() -> ExitCode {
    let command = match parse_invocation(std::env::args().skip(1)) {
        Ok(Invocation::Check(command)) => command,
        Ok(Invocation::Version) => {
            let mut output = std::io::stdout().lock();
            let written = output
                .write_all(version_line().as_bytes())
                .and_then(|()| output.flush());
            return ExitCode::from(if written.is_ok() { 0 } else { 2 });
        }
        Err(_) => {
            let _ = std::io::stderr().write_all(SYNOPSIS.as_bytes());
            return ExitCode::from(2);
        }
    };
    let (verifier, trust) = verifier_of_this_program();
    let context = Context {
        verifier: verifier.as_ref(),
        trust: &trust,
        transport: &transport,
        downloads: &download_directory,
    };
    ExitCode::from(run(&command, &context, &mut std::io::stdout().lock()))
}
