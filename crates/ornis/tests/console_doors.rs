//! The doors of the console that ask the computer (ARC-2.2), and what a fault leaves of a choice (ARC-4.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::console::{Probe, ProgramProbe, SimulatedProbe};
use ornis_configuration::{Configuration, OutsideCopy};
use ornis_durable::Fault;
use ornis_module::{Hosted, HostedSettings};
use serde_json::json;
use std::path::PathBuf;
use support::{Bench, body};

/// The service `module` of an installation, whose probe is a command of the program `ornis` itself.
fn service(bench: &Bench, module: &str, arguments: &[&str]) -> Hosted {
    let services = bench.world.rotating.computer.installation.services().into_iter();
    let mut services = services.map(|service| service.hosted);
    let mut hosted = services
        .find(|hosted| hosted.held_as.as_deref() == Some(module))
        .expect("a service");
    hosted.program = PathBuf::from(env!("CARGO_BIN_EXE_ornis"));
    hosted.probe = Some(arguments.iter().map(|argument| (*argument).to_owned()).collect());
    hosted.settings = None;
    hosted
}

/// What every probe does: it says whether that service answers, each time as it is then.
fn conforms(probe: &dyn Probe, (answers, does_not): (&Hosted, &Hosted)) {
    for _ in 0..2 {
        assert!(probe.answers(answers));
        assert!(!probe.answers(does_not));
    }
}

#[test]
fn arc_2_2_and_dlv_8_4_the_real_probe_and_that_of_the_tests_conform() {
    let bench = Bench::new("probes");
    let (right, wrong) = (
        service(&bench, "ceyx", &["--version"]),
        service(&bench, "accipiter", &["--nothing"]),
    );
    conforms(&ProgramProbe, (&right, &wrong));
    let simulated = SimulatedProbe::default();
    simulated.fail(&["accipiter"]);
    conforms(&simulated, (&right, &wrong));
    // One that is not there, and one whose settings nobody can read, do not answer; one without a probe does while it runs.
    let absent = Hosted {
        program: PathBuf::from("/absent/program"),
        ..right.clone()
    };
    let unread = Hosted {
        settings: Some(HostedSettings {
            file: PathBuf::from("/absent/settings.json"),
            names: Default::default(),
            own: Default::default(),
        }),
        ..right.clone()
    };
    assert!(!ProgramProbe.answers(&absent) && !ProgramProbe.answers(&unread));
    assert!(ProgramProbe.answers(&Hosted { probe: None, ..wrong }));
}

/// A disk that fails at each write of the choice: either everything says it, or the notice is there and the press works again.
#[test]
fn arc_4_4_and_adm_1_12_a_fault_at_each_write_of_not_wanted_leaves_the_notice_or_the_choice() {
    let mut failed = 0;
    for call in 0..12 {
        let bench = Bench::new(&format!("fault-{call}"));
        let eva = bench.enter("eva");
        bench.behind.pieces.look();
        bench.settle();
        let find = |bench: &Bench| {
            let home = body(&bench.ask(&eva, "/api/1/installation"));
            let notices = home["notices"].as_array().expect("notices").clone();
            let one = notices.into_iter().find(|one| one["text"] == "notice.outside-copy")?;
            Some(format!(
                "/api/1/notices/{}/answer",
                one["notice"].as_str().expect("a name")
            ))
        };
        let path = find(&bench).expect("it is there");
        bench.world.configuration.fault_at(call, Fault::Fail);
        let press = || {
            bench
                .give(&eva, ("PUT", &path), Some(json!({ "answer": "not_wanted" })))
                .status
        };
        let status = press();
        bench.settle();
        let chosen = || {
            Configuration::of_folder(&bench.world.configuration)
                .expect("whole")
                .seals
                .outside_copy
        };
        if status == 204 {
            assert_eq!((chosen(), find(&bench)), (Some(OutsideCopy::NotWanted), None), "{call}");
            continue;
        }
        assert_eq!(
            (status, chosen(), find(&bench)),
            (500, None, Some(path.clone())),
            "{call}"
        );
        assert_eq!((press(), chosen()), (204, Some(OutsideCopy::NotWanted)), "{call}");
        failed += 1;
    }
    assert!(
        (1..12).contains(&failed),
        "some of the calls are writes of the choice: {failed}"
    );
}
