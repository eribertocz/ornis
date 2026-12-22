//! A whole run of the program against an invented candidate on this computer.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test file: a failed expectation is a failed test"
)]

use crate::support::{self, FakeCandidate};
use ornis_clock::SystemClock;
use ornis_names::{
    InstallationName, RegisterFailure, Registration, Responder, ResponderError, ResponderKind, ServiceName,
};
use ornis_practical_test::candidate::CandidateName;
use ornis_practical_test::candidate_file::sha256_hexadecimal;
use ornis_practical_test::catalog::{Key, Message};
use ornis_practical_test::dispatch::Actions;
use ornis_practical_test::download::Fetch;
use ornis_practical_test::environment::{Environment, Ports};
use ornis_practical_test::firewall::{Firewall, Rule};
use ornis_practical_test::http::{Request, collect};
use ornis_practical_test::layout::{LEAF_FILE, LEAF_KEY_FILE, Layout};
use ornis_practical_test::name_question::{NameQuestion, Proof};
use ornis_practical_test::network::NetworkCategory;
use ornis_practical_test::output::Output;
use ornis_practical_test::pins::Pins;
use ornis_practical_test::program::Program;
use ornis_practical_test::randomness::FixedRandomness;
use ornis_practical_test::server::{Answering, answer, serve};
use ornis_practical_test::service::{ServiceManager, ServiceSpec};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use std::net::{IpAddr, Ipv4Addr, TcpListener};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

const PROGRAM: &[u8] = b"an invented candidate";
const URL: &str = "https://github.com/example/candidate/releases/download/v3.3.0/pocket-id_linux_amd64";

/// The texts of a run, shared with the thread that runs it.
#[derive(Clone, Default)]
pub struct Shared(pub Arc<Mutex<Vec<Message>>>);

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
    /// A port another program takes once the service starts, and its listener.
    taken: Option<u16>,
    holder: Mutex<Option<TcpListener>>,
}

impl ServiceManager for InventedServices {
    fn start(&self, spec: &ServiceSpec) -> std::io::Result<()> {
        self.started
            .lock()
            .expect("the calls")
            .push(format!("start {}", spec.candidate));
        if let Some(port) = self.taken {
            let listener = TcpListener::bind(("127.0.0.1", port)).expect("the port to take");
            *self.holder.lock().expect("the holder") = Some(listener);
        }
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

/// A responder that registers every name, and finds each on the device `1` when it gives one.
struct Quiet(Arc<Mutex<Vec<String>>>, Option<IpAddr>);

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
        Ok(self.1)
    }

    fn register(&self, name: &ServiceName, _: &[IpAddr]) -> Result<Box<dyn Registration>, RegisterFailure> {
        self.0.lock().expect("the names").push(name.host());
        Ok(Box::new(Kept))
    }
}

/// The question of the names, which only writes down each name and gives `proof`.
struct InventedQuestion {
    proof: Proof,
    journal: Arc<Mutex<Vec<String>>>,
}

impl NameQuestion for InventedQuestion {
    fn prove(&self, host: &str, address: IpAddr) -> Proof {
        let line = format!("ask {host} {address}");
        self.journal.lock().expect("the journal").push(line);
        self.proof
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

pub struct Run {
    pub texts: Shared,
    pub services: Arc<Mutex<Vec<String>>>,
    pub names: Arc<Mutex<Vec<String>>>,
    pub interrupt: mpsc::Sender<()>,
    pub thread: std::thread::JoinHandle<u8>,
    pub ports: Ports,
}

/// What a run finds on the computer and on the network.
pub struct Setup {
    pub data: std::path::PathBuf,
    pub candidate: Arc<FakeCandidate>,
    pub ports: Ports,
    pub proof: Proof,
    pub network: Option<NetworkCategory>,
    pub taken: Option<u16>,
    pub other_device: Option<IpAddr>,
}

impl Setup {
    /// A computer where everything goes well.
    pub fn new(data: std::path::PathBuf) -> Self {
        Self {
            data,
            candidate: Arc::new(FakeCandidate::default()),
            ports: Ports {
                listen: IpAddr::V4(Ipv4Addr::LOCALHOST),
                http: free_port(),
                https: free_port(),
                candidate: free_port(),
            },
            proof: Proof::Answered,
            network: Some(NetworkCategory::Private),
            taken: None,
            other_device: None,
        }
    }
}

pub fn start(data: std::path::PathBuf, runtime: tokio::runtime::Handle) -> Run {
    start_with(Setup::new(data), runtime)
}

pub fn start_with(setup: Setup, runtime: tokio::runtime::Handle) -> Run {
    let Setup {
        data,
        candidate,
        ports,
        proof,
        network,
        taken,
        other_device,
    } = setup;
    *candidate.origin.lock().expect("the origin") = format!("https://office-id.local:{}", ports.candidate);
    let services = Arc::new(Mutex::new(Vec::new()));
    let names = Arc::new(Mutex::new(Vec::new()));
    let (interrupt, interrupted) = mpsc::channel();
    let interrupted = Arc::new(Mutex::new(Some(interrupted)));
    let texts = Shared::default();
    let (thread_services, thread_names, mut output) = (Arc::clone(&services), Arc::clone(&names), texts.clone());
    let (thread_firewall, thread_question) = (Arc::clone(&names), Arc::clone(&names));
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
                taken,
                holder: Mutex::new(None),
            }),
            responder: Box::new(move || {
                thread_names.lock().expect("the journal").push("responder".to_owned());
                Ok(Box::new(Quiet(Arc::clone(&thread_names), other_device)) as Box<dyn Responder>)
            }),
            addresses: vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))],
            ports,
            readiness: (Duration::from_millis(20), Duration::from_secs(10)),
            firewall: Some(Box::new(InventedFirewall(thread_firewall))),
            question: Box::new(InventedQuestion {
                proof,
                journal: thread_question,
            }),
            network: Box::new(move |_| network),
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

pub fn wait_for_ready(texts: &Shared) {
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
