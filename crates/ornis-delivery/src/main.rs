//! The program `ornis-delivery` (DLV-14.2): parses its arguments, then runs the check.
#![forbid(unsafe_code)]

use ornis_delivery::arguments::{SYNOPSIS, parse};
use ornis_delivery::https::Https;
use ornis_delivery::run::{Context, run};
use ornis_delivery::sigstore::verifier_of_this_program;
use ornis_delivery::transport::Transport;
use ornis_findings::{Module, Version};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

/// The transport of `--release`.
fn transport() -> Option<Box<dyn Transport>> {
    Https::new().map(|https| Box::new(https) as Box<dyn Transport>)
}

/// A directory of its own for the files of one downloaded release, under the system's
/// temporary directory.
fn downloads(module: Module, version: &Version) -> PathBuf {
    let name = format!(
        "ornis-delivery-{}-{}-{}",
        module.as_str(),
        version.as_str(),
        std::process::id()
    );
    std::env::temp_dir().join(name)
}

fn main() -> ExitCode {
    let Ok(command) = parse(std::env::args().skip(1)) else {
        let _ = std::io::stderr().write_all(SYNOPSIS.as_bytes());
        return ExitCode::from(2);
    };
    let (verifier, trust) = verifier_of_this_program();
    let context = Context {
        verifier: verifier.as_ref(),
        trust: &trust,
        transport: &transport,
        downloads: &downloads,
    };
    ExitCode::from(run(&command, &context, &mut std::io::stdout().lock()))
}
