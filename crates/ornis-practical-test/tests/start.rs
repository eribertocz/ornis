//! A whole run of `start` and `stop` against an invented candidate on this computer (PRT-2.3,
//! PRT-2.5, PRT-3.3, PRT-4.1, PRT-4.2): every step, the one-time link printed once and written
//! nowhere, and no key, token or secret printed.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;
mod whole_run;

use ornis_authority::{Certificate, fingerprint_text, sha256_fingerprint};
use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::connection::trusting_root;
use ornis_practical_test::dispatch::SUCCESS;
use ornis_practical_test::environment::Ports;
use ornis_practical_test::http::{Request, exchange};
use ornis_practical_test::layout::Layout;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use support::{ONE_TIME_TOKEN, TemporaryFolder};
use whole_run::{start, wait_for_ready};

fn http_get(port: u16, path: &str) -> Vec<u8> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the root pages");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: office.local\r\nConnection: close\r\n\r\n"
    )
    .expect("a request");
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).expect("an answer");
    answer
}

#[test]
fn prt_2_5_a_whole_run_prints_the_link_once_writes_it_nowhere_and_prints_no_secret() {
    let folder = TemporaryFolder::new("prt-2-5");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let data = folder.path().join("data");
    let run = start(data.clone(), runtime.handle().clone());
    wait_for_ready(&run.texts);
    let lines = run
        .texts
        .0
        .lock()
        .expect("the texts")
        .iter()
        .map(|message| support::english().render(message))
        .collect::<Vec<_>>();
    assert_eq!(
        lines.last().map(String::as_str),
        Some("Ready. On each device, first open http://office.local/root, then https://office.local/."),
        "{lines:?}"
    );
    let root_pem = std::fs::read_to_string(data.join("authority/root.pem")).expect("the root");
    let root = Certificate::from_pem(&root_pem).expect("a root");
    assert_root_pages(run.ports.http, &root);
    assert_test_client(&runtime, run.ports, &root);
    run.interrupt.send(()).expect("the interrupt");
    assert_eq!(run.thread.join().expect("the run"), SUCCESS);
    let texts = run.texts.0.lock().expect("the texts").clone();
    let keys: Vec<Key> = texts.iter().map(Message::key).collect();
    assert_eq!(
        keys,
        vec![
            Key::StepCandidate,
            Key::StepAuthority,
            Key::StepNames,
            Key::StepService,
            Key::FirstAdministrator,
            Key::StepClient,
            Key::Ready,
            Key::Stopped
        ]
    );
    let printed = texts
        .iter()
        .map(|message| support::english().render(message))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(printed.matches(ONE_TIME_TOKEN).count(), 1);
    let layout = Layout::new(
        ornis_practical_test::layout::System::current(),
        data.clone(),
        CandidateName::PocketId,
    );
    let administration_key = std::fs::read_to_string(layout.credentials().join("static-api-key")).expect("the key");
    for secret in [administration_key.as_str(), "PRIVATE KEY", "BEGIN CERTIFICATE"] {
        assert!(!printed.contains(secret), "{secret}");
    }
    for (path, bytes) in folder.files() {
        assert!(
            !String::from_utf8_lossy(&bytes).contains(ONE_TIME_TOKEN),
            "{}",
            path.display()
        );
    }
    assert_eq!(
        *run.services.lock().expect("the calls"),
        ["start pocket-id", "stop pocket-id"]
    );
    assert!(printed.contains("Publishing the names with mdns-sd."));
    assert!(!data.join("running").exists());
}

#[test]
fn prt_2_10_the_three_rules_exist_before_the_names_are_published_and_none_is_left() {
    let folder = TemporaryFolder::new("prt-2-10");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("a runtime");
    let run = start(folder.path().join("data"), runtime.handle().clone());
    wait_for_ready(&run.texts);
    assert_eq!(
        *run.names.lock().expect("the journal"),
        [
            "open ornis-practical-test-pocket-id TCP 8443",
            "open ornis-practical-test TCP 80,443",
            "open ornis-practical-test-names UDP 5353",
            "responder",
            "office.local",
            "office-id.local",
            "ask office.local 192.0.2.10",
            "ask office-id.local 192.0.2.10",
        ]
    );
    run.interrupt.send(()).expect("the interrupt");
    assert_eq!(run.thread.join().expect("the run"), SUCCESS);
    let journal = run.names.lock().expect("the journal");
    for name in [
        "ornis-practical-test-pocket-id",
        "ornis-practical-test",
        "ornis-practical-test-names",
    ] {
        assert!(journal[8..].contains(&format!("close {name}")), "{journal:?}");
    }
}

fn assert_root_pages(port: u16, root: &Certificate) {
    let certificate = http_get(port, "/root");
    assert!(certificate.starts_with(b"HTTP/1.1 200"));
    assert!(certificate.ends_with(root.der()));
    let page = String::from_utf8_lossy(&http_get(port, "/")).into_owned();
    assert!(page.contains(&fingerprint_text(&sha256_fingerprint(root))));
    assert!(page.contains("<svg"));
    assert!(http_get(port, "/other").starts_with(b"HTTP/1.1 404"));
}

fn assert_test_client(runtime: &tokio::runtime::Runtime, ports: Ports, root: &Certificate) {
    let config = trusting_root(root).expect("a client of the root");
    let address = SocketAddr::new(ports.listen, ports.https);
    let answer = runtime
        .block_on(exchange(config, address, "office.local", &Request::get("/")))
        .expect("the test client answers over TLS with its leaf");
    assert_eq!(answer.status, 302);
    let location = answer.header("location").expect("a redirect").to_owned();
    assert!(location.starts_with(&format!(
        "https://office-id.local:{}/authorize?response_type=code",
        ports.candidate
    )));
    assert!(location.contains("max_age=0") && location.contains("code_challenge_method=S256"));
}
