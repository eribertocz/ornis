//! What `start` says when it cannot go on, or when no device would reach it: a port in use
//! (PRT-2.11), a network that is not private (PRT-2.12), a name nobody or another device answers
//! (PRT-4.4), and a start after one that failed (PRT-3.3).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;
mod whole_run;

use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::dispatch::{FAILED, SUCCESS};
use ornis_practical_test::environment::Ports;
use ornis_practical_test::name_question::Proof;
use ornis_practical_test::network::NetworkCategory;
use ornis_practical_test::ports::taken_port;
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::sync::Arc;
use support::{ONE_TIME_TOKEN, TemporaryFolder};
use whole_run::{Run, Setup, start_with, wait_for_ready};

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime")
}

fn hold(port: u16) -> TcpListener {
    TcpListener::bind(("127.0.0.1", port)).expect("the port to hold")
}

/// The texts of `run`, which failed.
fn failed_texts(run: Run) -> Vec<Message> {
    assert_eq!(run.thread.join().expect("the run"), FAILED);
    let texts = run.texts.0.lock().expect("the texts");
    texts.clone()
}

/// The texts of `run`, interrupted once it is ready.
fn ready_texts(run: Run) -> Vec<Message> {
    wait_for_ready(&run.texts);
    run.interrupt.send(()).expect("the interrupt");
    assert_eq!(run.thread.join().expect("the run"), SUCCESS);
    let texts = run.texts.0.lock().expect("the texts");
    texts.clone()
}

fn keys(texts: &[Message]) -> Vec<Key> {
    texts.iter().map(Message::key).collect()
}

#[test]
fn prt_2_11_a_port_held_by_another_program_ends_start_before_any_step() {
    let runtime = runtime();
    let ports_of: [fn(&Ports) -> u16; 3] = [|ports| ports.http, |ports| ports.https, |ports| ports.candidate];
    for port_of in ports_of {
        let folder = TemporaryFolder::new("prt-2-11");
        let data = folder.path().join("data");
        let setup = Setup::new(data.clone());
        let port = port_of(&setup.ports);
        let _held = hold(port);
        let run = start_with(setup, runtime.handle().clone());
        let (services, names) = (Arc::clone(&run.services), Arc::clone(&run.names));
        assert_eq!(
            failed_texts(run),
            [Message::new(Key::PortTaken).with("port", port.to_string())]
        );
        assert!(!data.exists());
        assert!(services.lock().expect("the calls").is_empty());
        assert!(names.lock().expect("the journal").is_empty());
    }
}

#[test]
fn prt_2_11_the_first_port_in_order_is_named_and_the_check_leaves_none_busy() {
    let folder = TemporaryFolder::new("prt-2-11-order");
    let ports = Setup::new(folder.path().to_path_buf()).ports;
    assert_eq!(taken_port(&ports), None);
    let candidate = hold(ports.candidate);
    let https = hold(ports.https);
    assert_eq!(taken_port(&ports), Some(ports.https));
    let http = hold(ports.http);
    assert_eq!(taken_port(&ports), Some(ports.http));
    drop((http, https));
    assert_eq!(taken_port(&ports), Some(ports.candidate));
    drop(candidate);
    assert_eq!(taken_port(&ports), None);
    let _free = [ports.http, ports.https, ports.candidate].map(hold);
}

#[test]
fn prt_2_11_a_port_held_only_on_the_loopback_address_is_in_use() {
    let folder = TemporaryFolder::new("prt-2-11-loopback");
    let ports = Ports {
        listen: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        ..Setup::new(folder.path().to_path_buf()).ports
    };
    let _held = hold(ports.candidate);
    assert_eq!(taken_port(&ports), Some(ports.candidate));
}

#[test]
fn prt_2_12_a_network_that_is_not_private_is_told_after_ready() {
    let runtime = runtime();
    let cases = [
        (Some(NetworkCategory::Public), true),
        (Some(NetworkCategory::Domain), true),
        (Some(NetworkCategory::Private), false),
        (None, false),
    ];
    for (network, told) in cases {
        let folder = TemporaryFolder::new("prt-2-12");
        let mut setup = Setup::new(folder.path().join("data"));
        setup.network = network;
        let texts = keys(&ready_texts(start_with(setup, runtime.handle().clone())));
        let expected: &[Key] = if told {
            &[Key::Ready, Key::Network, Key::Stopped]
        } else {
            &[Key::StepClient, Key::Ready, Key::Stopped]
        };
        assert_eq!(&texts[texts.len() - 3..], expected, "{network:?}");
    }
}

#[test]
fn prt_4_4_a_silent_name_fails_the_step_of_the_names() {
    let folder = TemporaryFolder::new("prt-4-4-silent");
    let mut setup = Setup::new(folder.path().join("data"));
    setup.proof = Proof::Silent;
    let runtime = runtime();
    let run = start_with(setup, runtime.handle().clone());
    let services = Arc::clone(&run.services);
    let texts = failed_texts(run);
    assert_eq!(texts[3], Message::new(Key::NameSilent).with("name", "office.local"));
    let step = "Publishing the names with mdns-sd.";
    assert_eq!(texts[4..], [Message::new(Key::Failed).with("step", step)]);
    assert!(services.lock().expect("the calls").is_empty());
}

#[test]
fn prt_4_4_a_name_another_device_answers_is_told_with_its_address() {
    let folder = TemporaryFolder::new("prt-4-4-taken");
    let mut setup = Setup::new(folder.path().join("data"));
    setup.proof = Proof::Taken(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 77)));
    let runtime = runtime();
    let texts = failed_texts(start_with(setup, runtime.handle().clone()));
    let taken = Message::new(Key::NameTaken)
        .with("name", "office.local")
        .with("address", "192.0.2.77");
    assert_eq!(texts[3], taken);
    assert_eq!(keys(&texts[4..]), [Key::Failed]);
}

#[test]
fn prt_4_4_a_name_the_responder_finds_on_another_device_is_told_with_its_address() {
    let folder = TemporaryFolder::new("prt-4-4-responder");
    let mut setup = Setup::new(folder.path().join("data"));
    setup.other_device = Some(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 78)));
    let runtime = runtime();
    let texts = failed_texts(start_with(setup, runtime.handle().clone()));
    let taken = Message::new(Key::NameTaken)
        .with("name", "office.local")
        .with("address", "192.0.2.78");
    assert_eq!(texts[3], taken);
    assert_eq!(keys(&texts[4..]), [Key::Failed]);
}

#[test]
fn prt_3_3_a_start_after_one_that_failed_at_step_5_prints_a_new_link() {
    let folder = TemporaryFolder::new("prt-3-3");
    let data = folder.path().join("data");
    let runtime = runtime();
    let mut first = Setup::new(data.clone());
    first.taken = Some(first.ports.https);
    let candidate = Arc::clone(&first.candidate);
    let texts = keys(&failed_texts(start_with(first, runtime.handle().clone())));
    assert_eq!(texts[4..], [Key::FirstAdministrator, Key::StepClient, Key::Failed]);
    let mut second = Setup::new(data);
    second.candidate = Arc::clone(&candidate);
    let texts = ready_texts(start_with(second, runtime.handle().clone()));
    let link = texts
        .iter()
        .find(|text| text.key() == Key::FirstAdministrator)
        .expect("a link");
    assert!(support::english().render(link).ends_with(ONE_TIME_TOKEN));
    let calls = candidate.calls();
    let made = |call: &str| calls.iter().filter(|made| *made == call).count();
    assert_eq!(made("POST /api/admin/users"), 1);
    assert_eq!(made("POST /api/admin/users/user-1/one-time-access-token"), 2);
    assert_eq!(made("PUT /api/admin/clients/ornis-practical-test"), 1);
}
