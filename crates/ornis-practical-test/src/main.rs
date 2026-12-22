//! The program `ornis-practical-test` (PRT-2.2): its arguments, then `start`, `stop`,
//! `--version`, or on Windows the service host.
#![forbid(unsafe_code)]

use ornis_clock::SystemClock;
use ornis_names::local_responder;
use ornis_practical_test::catalog::{Catalog, Language};
use ornis_practical_test::dispatch::{FAILED, dispatch};
use ornis_practical_test::download::Download;
use ornis_practical_test::environment::{Environment, Ports};
use ornis_practical_test::firewall::system_firewall;
use ornis_practical_test::language::system_language;
use ornis_practical_test::name_question::MulticastQuestion;
use ornis_practical_test::names::local_addresses;
use ornis_practical_test::network::system_network_category;
use ornis_practical_test::output::Printer;
use ornis_practical_test::pins::{Pins, this_platform};
use ornis_practical_test::program::{Program, system_data, system_interrupts};
use ornis_practical_test::provider::{READY_LIMIT, READY_PAUSE};
use ornis_practical_test::randomness::SystemRandomness;
use ornis_practical_test::service::system_service_manager;
use std::process::ExitCode;
use std::sync::Arc;

/// The environment of this system.
fn system_environment(runtime: tokio::runtime::Handle) -> Option<Environment> {
    Some(Environment {
        fetch: Box::new(Download::new(runtime.clone()).ok()?),
        runtime,
        pins: Pins::pinned().ok()?,
        platform: this_platform().to_owned(),
        clock: Box::new(SystemClock),
        randomness: Arc::new(SystemRandomness),
        services: system_service_manager(),
        responder: Box::new(local_responder),
        addresses: local_addresses(),
        ports: Ports::SYSTEM,
        readiness: (READY_PAUSE, READY_LIMIT),
        firewall: system_firewall(),
        question: Box::new(MulticastQuestion::NETWORK),
        network: Box::new(system_network_category),
    })
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let catalog = Catalog::of(system_language()).or_else(|_| Catalog::of(Language::English));
    let (Ok(catalog), Ok(runtime)) = (
        catalog,
        tokio::runtime::Builder::new_multi_thread().enable_all().build(),
    ) else {
        return ExitCode::from(FAILED);
    };
    let Some(environment) = system_environment(runtime.handle().clone()) else {
        return ExitCode::from(FAILED);
    };
    let mut program = Program {
        environment,
        data: system_data(),
        interrupts: system_interrupts(runtime.handle().clone()),
        check_administrator: true,
    };
    let mut output = Printer::new(catalog, std::io::stdout());
    let code = dispatch(&arguments, &mut program, &mut output, &mut std::io::stdout());
    drop(program);
    runtime.shutdown_background();
    ExitCode::from(code)
}
