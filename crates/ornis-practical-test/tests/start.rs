//! A whole run of `start` and `stop` against an invented candidate on this computer (PRT-2.3,
//! PRT-2.5, PRT-3.3, PRT-4.1, PRT-4.2): every step, the one-time link printed once and written
//! nowhere, and no key, token or secret printed.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_authority::{Certificate, fingerprint_text, sha256_fingerprint};
use ornis_clock::SystemClock;
use ornis_names::{
    InstallationName, RegisterFailure, Registration, Responder, ResponderError, ResponderKind, ServiceName,
};
use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::candidate_file::sha256_hexadecimal;
use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::connection::trusting_root;
use ornis_practical_test::dispatch::{Actions, SUCCESS};
use ornis_practical_test::download::Fetch;
use ornis_practical_test::environment::{Environment, Ports};
use ornis_practical_test::firewall::{Firewall, Rule};
use ornis_practical_test::http::{Request, collect, exchange};
use ornis_practical_test::layout::{LEAF_FILE, LEAF_KEY_FILE, Layout};
use ornis_practical_test::output::Output;
use ornis_practical_test::pins::Pins;
use ornis_practical_test::program::Program;
use ornis_practical_test::randomness::FixedRandomness;
use ornis_practical_test::server::{Answering, answer, serve};
use ornis_practical_test::service::{ServiceManager, ServiceSpec};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use support::{FakeCandidate, ONE_TIME_TOKEN, TemporaryFolder};

const PROGRAM: &[u8] = b"an invented candidate";
const URL: &str = "https://github.com/example/candidate/releases/download/v3.3.0/pocket-id_linux_amd64";

/// The texts of a run, shared with the thread that runs it.
#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<Message>>>);

impl Output for Shared {
    fn line(&mut self, message: &Message) {
        self.0.lock().expect("the texts").push(message.clone());
    }

    fn render(&self, message: &Message) -> String {
        support::english().render(message)
    }
}

struct Served;

impl Fetch for Served {
    fn fetch(&self, url: &str) -> std::io::Result<Vec<u8>> {
        assert_eq!(url, URL);
        Ok(PROGRAM.to_vec())
    }
}

/// A service manager that "starts the candidate" as the invented candidate, served over TLS with
/// the leaf the run wrote among its credentials.
struct InventedServices {
    runtime: tokio::runtime::Handle,
    candidate: Arc<FakeCandidate>,
    port: u16,
    started: Arc<Mutex<Vec<String>>>,
}

impl ServiceManager for InventedServices {
    fn start(&self, spec: &ServiceSpec) -> std::io::Result<()> {
        self.started
            .lock()
            .expect("the calls")
            .push(format!("start {}", spec.candidate));
        let credentials = spec.layout.credentials();
        let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(credentials.join(LEAF_FILE))
            .expect("the leaf")
            .collect::<Result<_, _>>()
            .expect("the chain");
        let key = PrivateKeyDer::from_pem_file(credentials.join(LEAF_KEY_FILE)).expect("the key");
        let config =
            rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
                .with_safe_default_protocol_versions()
                .expect("versions")
                .with_no_client_auth()
                .with_single_cert(chain, key)
                .expect("a server configuration");
        let listener = self
            .runtime
            .block_on(tokio::net::TcpListener::bind(("127.0.0.1", self.port)))
            .expect("the port of the candidate");
        let candidate = Arc::clone(&self.candidate);
        let handler = Arc::new(move |request: hyper::Request<hyper::body::Incoming>| {
            let candidate = Arc::clone(&candidate);
            Box::pin(async move {
                let method = request.method().as_str().to_owned();
                let target = request
                    .uri()
                    .path_and_query()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                let headers = request
                    .headers()
                    .iter()
                    .map(|(name, value)| (name.as_str().to_owned(), value.to_str().unwrap_or("").to_owned()))
                    .collect();
                let body = collect(request.into_body()).await.unwrap_or_default();
                let (status, value) = candidate.answer(&Request {
                    method,
                    target,
                    headers,
                    body,
                });
                answer(status, "application/json", value.to_string())
            }) as Answering
        });
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let _server = self.runtime.spawn(serve(listener, Some(acceptor), handler));
        Ok(())
    }

    fn stop(&self, candidate: CandidateName, _: &Layout) -> std::io::Result<()> {
        self.started
            .lock()
            .expect("the calls")
            .push(format!("stop {candidate}"));
        Ok(())
    }
}

struct Kept;

impl Registration for Kept {}

/// A responder that answers no name and registers every one.
struct Quiet(Arc<Mutex<Vec<String>>>);

/// A firewall that only writes down the rules it is asked to add and remove, in the journal of the
/// names.
struct InventedFirewall(Arc<Mutex<Vec<String>>>);

impl Firewall for InventedFirewall {
    fn open(&self, rule: &Rule<'_>) -> bool {
        let line = format!("open {} {} {}", rule.name, rule.protocol.as_str(), rule.ports);
        self.0.lock().expect("the journal").push(line);
        true
    }

    fn close(&self, name: &str) {
        self.0.lock().expect("the journal").push(format!("close {name}"));
    }
}

impl Responder for Quiet {
    fn kind(&self) -> ResponderKind {
        ResponderKind::Own
    }

    fn answering_address(&self, _: &ServiceName) -> Result<Option<IpAddr>, ResponderError> {
        Ok(None)
    }

    fn register(&self, name: &ServiceName, _: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        self.0.lock().expect("the names").push(name.host());
        Ok(Box::new(Kept))
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("an address")
        .port()
}

fn pins() -> Pins {
    let pinned = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/platform/practical-test.json"
    ))
    .expect("the pinned file");
    let mut document: serde_json::Value = serde_json::from_str(&pinned).expect("JSON");
    document["candidates"][0]["files"] = serde_json::json!([
        {"platform": ornis_practical_test::pins::this_platform(), "url": URL, "sha256": sha256_hexadecimal(PROGRAM)}
    ]);
    Pins::parse(&document.to_string()).expect("the invented pins")
}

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

struct Run {
    texts: Shared,
    services: Arc<Mutex<Vec<String>>>,
    names: Arc<Mutex<Vec<String>>>,
    interrupt: mpsc::Sender<()>,
    thread: std::thread::JoinHandle<u8>,
    ports: Ports,
}

fn start(data: std::path::PathBuf, runtime: tokio::runtime::Handle) -> Run {
    let candidate = Arc::new(FakeCandidate::default());
    let ports = Ports {
        listen: IpAddr::V4(Ipv4Addr::LOCALHOST),
        http: free_port(),
        https: free_port(),
        candidate: free_port(),
    };
    *candidate.origin.lock().expect("the origin") = format!("https://office-id.local:{}", ports.candidate);
    let services = Arc::new(Mutex::new(Vec::new()));
    let names = Arc::new(Mutex::new(Vec::new()));
    let (interrupt, interrupted) = mpsc::channel();
    let interrupted = Arc::new(Mutex::new(Some(interrupted)));
    let texts = Shared::default();
    let (thread_services, thread_names, mut output) = (Arc::clone(&services), Arc::clone(&names), texts.clone());
    let thread_firewall = Arc::clone(&names);
    let thread = std::thread::spawn(move || {
        let environment = Environment {
            runtime: runtime.clone(),
            pins: pins(),
            platform: ornis_practical_test::pins::this_platform().to_owned(),
            clock: Box::new(SystemClock),
            randomness: Arc::new(FixedRandomness(9)),
            fetch: Box::new(Served),
            services: Box::new(InventedServices {
                runtime,
                candidate,
                port: ports.candidate,
                started: thread_services,
            }),
            responder: Box::new(move || {
                thread_names.lock().expect("the journal").push("responder".to_owned());
                Ok(Box::new(Quiet(Arc::clone(&thread_names))) as Box<dyn Responder>)
            }),
            addresses: vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))],
            ports,
            readiness: (Duration::from_millis(20), Duration::from_secs(10)),
            firewall: Some(Box::new(InventedFirewall(thread_firewall))),
        };
        let mut program = Program {
            environment,
            data,
            interrupts: Box::new(move || interrupted.lock().expect("the interrupt").take().expect("one start")),
            check_administrator: false,
        };
        let installation = InstallationName::parse("office").expect("a name");
        program.start(&installation, CandidateName::PocketId, &mut output)
    });
    Run {
        texts,
        services,
        names,
        interrupt,
        thread,
        ports,
    }
}

fn wait_for_ready(texts: &Shared) {
    for _ in 0..500 {
        if texts
            .0
            .lock()
            .expect("the texts")
            .iter()
            .any(|message| matches!(message.key(), Key::Ready | Key::Failed))
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
        assert!(journal[6..].contains(&format!("close {name}")), "{journal:?}");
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
    let location = answer.location.expect("a redirect");
    assert!(location.starts_with(&format!(
        "https://office-id.local:{}/authorize?response_type=code",
        ports.candidate
    )));
    assert!(location.contains("max_age=0") && location.contains("code_challenge_method=S256"));
}
