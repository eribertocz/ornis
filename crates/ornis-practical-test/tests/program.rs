//! The synopsis, the exit codes, the rights and the steps of the program (PRT-2.1 to PRT-2.3,
//! PRT-2.6).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_names::InstallationName;
use ornis_practical_test::arguments::{Invocation, WrongUse, parse_invocation, version_line};
use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::dispatch::{Actions, FAILED, SUCCESS, WRONG_USE, dispatch};
use ornis_practical_test::output::Output;
use ornis_practical_test::steps::{Step, StepFailed, Steps, run_steps};
use support::Recorder;

#[derive(Default)]
struct Calls {
    administrator: bool,
    started: Vec<(String, CandidateName)>,
    stopped: usize,
}

impl Actions for Calls {
    fn is_administrator(&self) -> bool {
        self.administrator
    }

    fn start(&mut self, installation: &InstallationName, candidate: CandidateName, _: &mut dyn Output) -> u8 {
        self.started.push((installation.to_string(), candidate));
        SUCCESS
    }

    fn stop(&mut self, _: &mut dyn Output) -> u8 {
        self.stopped += 1;
        SUCCESS
    }

    fn host(&mut self, _: CandidateName) -> u8 {
        SUCCESS
    }
}

fn run(arguments: &[&str], administrator: bool) -> (u8, Vec<Message>, Vec<u8>, Calls) {
    let mut calls = Calls {
        administrator,
        ..Calls::default()
    };
    let mut output = Recorder::default();
    let mut version = Vec::new();
    let code = dispatch(arguments, &mut calls, &mut output, &mut version);
    (code, output.messages, version, calls)
}

#[test]
fn prt_2_1_the_program_is_released_with_the_version_of_the_workspace_0_2_1() {
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.2.1");
    assert_eq!(version_line(), "ornis-practical-test 0.2.1\n");
}

#[test]
fn prt_2_2_the_synopsis_parses_start_stop_and_version() {
    assert_eq!(
        parse_invocation(["start", "office", "pocket-id"]),
        Ok(Invocation::Start {
            installation: InstallationName::parse("office").expect("a name"),
            candidate: CandidateName::PocketId,
        })
    );
    assert_eq!(
        parse_invocation(["start", "office", "rauthy"])
            .map(|invocation| matches!(invocation, Invocation::Start { .. })),
        Ok(true)
    );
    assert_eq!(parse_invocation(["stop"]), Ok(Invocation::Stop));
    assert_eq!(parse_invocation(["--version"]), Ok(Invocation::Version));
}

#[test]
fn prt_2_2_version_prints_one_line_on_standard_output_and_exits_0() {
    let (code, messages, version, _) = run(&["--version"], false);
    assert_eq!(code, SUCCESS);
    assert!(messages.is_empty());
    assert_eq!(
        String::from_utf8(version).expect("text"),
        format!("ornis-practical-test {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn prt_2_2_every_wrong_use_prints_usage_alone_and_exits_2() {
    let wrong: [&[&str]; 11] = [
        &[],
        &["begin"],
        &["start"],
        &["start", "office"],
        &["start", "office", "pocket-id", "extra"],
        &["start", "-office", "pocket-id"],
        &["start", "Office", "pocket-id"],
        &["start", "of", "pocket-id"],
        &["start", "office", "keycloak"],
        &["stop", "now"],
        &["--version", "again"],
    ];
    for arguments in wrong {
        let (code, messages, version, calls) = run(arguments, true);
        assert_eq!(code, WRONG_USE, "{arguments:?}");
        assert_eq!(messages, vec![Message::new(Key::Usage)], "{arguments:?}");
        assert!(version.is_empty() && calls.started.is_empty() && calls.stopped == 0);
    }
}

#[test]
fn prt_2_2_the_host_form_exists_on_windows_only() {
    let parsed = parse_invocation(["host", "pocket-id"]);
    if cfg!(windows) {
        assert_eq!(
            parsed,
            Ok(Invocation::Host {
                candidate: CandidateName::PocketId
            })
        );
    } else {
        assert_eq!(parsed, Err(WrongUse));
    }
    assert_eq!(parse_invocation(["host", "keycloak"]), Err(WrongUse));
}

#[test]
fn prt_2_6_start_and_stop_without_administrator_rights_print_the_text_and_exit_1_before_any_step() {
    for arguments in [&["start", "office", "pocket-id"][..], &["stop"][..]] {
        let (code, messages, _, calls) = run(arguments, false);
        assert_eq!(code, FAILED);
        let expected = if cfg!(target_os = "macos") && arguments[0] == "start" {
            Key::Unsupported
        } else {
            Key::Administrator
        };
        assert_eq!(messages, vec![Message::new(expected)]);
        assert!(calls.started.is_empty() && calls.stopped == 0);
    }
}

#[test]
fn prt_2_6_with_administrator_rights_start_and_stop_run() {
    let (code, messages, _, calls) = run(&["start", "office", "pocket-id"], true);
    if cfg!(target_os = "macos") {
        assert_eq!((code, messages), (FAILED, vec![Message::new(Key::Unsupported)]));
    } else {
        assert_eq!(code, SUCCESS);
        assert_eq!(calls.started, vec![("office".to_owned(), CandidateName::PocketId)]);
    }
    let (code, _, _, calls) = run(&["stop"], true);
    assert_eq!((code, calls.stopped), (SUCCESS, 1));
}

#[test]
fn prt_2_6_the_effective_user_decides_root() {
    use ornis_practical_test::administrator::effective_user_is_root;
    assert!(effective_user_is_root("Name:\tx\nUid:\t1000\t0\t0\t0\n"));
    assert!(!effective_user_is_root("Name:\tx\nUid:\t0\t1000\t1000\t1000\n"));
    assert!(!effective_user_is_root("Name:\tx\n"));
}

/// Steps that fail at `failing`, recording what ran.
struct Scripted {
    failing: Option<Step>,
    ran: Vec<Step>,
}

impl Steps for Scripted {
    fn text(&mut self, step: Step) -> Message {
        Message::new(step.key())
            .with("candidate", "pocket-id")
            .with("version", "3.3.0")
            .with("responder", "avahi")
    }

    fn run(&mut self, step: Step, _: &mut dyn Output) -> Result<(), StepFailed> {
        self.ran.push(step);
        if self.failing == Some(step) {
            Err(StepFailed)
        } else {
            Ok(())
        }
    }

    fn ready(&self) -> Vec<Message> {
        let ready = Message::new(Key::Ready)
            .with("root", "http://office.local/root")
            .with("client", "https://office.local/");
        vec![ready]
    }
}

#[test]
fn prt_2_3_the_steps_run_in_order_and_end_with_ready() {
    let mut steps = Scripted {
        failing: None,
        ran: Vec::new(),
    };
    let mut output = Recorder::default();
    assert_eq!(run_steps(&mut steps, &mut output), Ok(()));
    assert_eq!(steps.ran, Step::ALL.to_vec());
    let keys: Vec<Key> = output.messages.iter().map(Message::key).collect();
    assert_eq!(
        keys,
        vec![
            Key::StepCandidate,
            Key::StepAuthority,
            Key::StepNames,
            Key::StepService,
            Key::StepClient,
            Key::Ready
        ]
    );
}

#[test]
fn prt_2_3_the_first_failure_prints_failed_with_its_step_and_nothing_after_it_starts() {
    for (index, failing) in Step::ALL.into_iter().enumerate() {
        let mut steps = Scripted {
            failing: Some(failing),
            ran: Vec::new(),
        };
        let mut output = Recorder::default();
        assert_eq!(run_steps(&mut steps, &mut output), Err(failing));
        assert_eq!(steps.ran, Step::ALL[..=index].to_vec());
        let last = output.messages.last().expect("a text");
        let text = support::english().render(&steps.text(failing));
        assert_eq!(last, &Message::new(Key::Failed).with("step", text));
        assert_eq!(output.messages.len(), index + 2);
    }
}
