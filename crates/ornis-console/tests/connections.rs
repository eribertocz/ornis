//! The connections of the console: its headers, its events, and what one that waits or says too much loses.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_console::{Limits, serve};
use rustls::pki_types::{PrivateKeyDer, ServerName};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use std::sync::Arc;
use std::time::Duration;
use support::{Bench, Browser, HOST, ORIGIN, TASK, task};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

const NAME: &str = "admin.acme.example";
const PATIENCE: Duration = Duration::from_millis(400);
const LONG: Duration = Duration::from_secs(10);
const LIMITS: Limits = Limits {
    connections: 6,
    of_one_address: 4,
    patience: PATIENCE,
};

/// A console that listens, and how a browser reaches it.
struct Listening {
    bench: Bench,
    address: std::net::SocketAddr,
    connector: TlsConnector,
    _tls: tokio::sync::watch::Sender<Arc<ServerConfig>>,
}

async fn listening(limits: Limits) -> Listening {
    let made = rcgen::generate_simple_self_signed([NAME.to_owned()]).expect("a certificate");
    let key = PrivateKeyDer::try_from(made.signing_key.serialize_der()).expect("a key");
    let certificate = made.cert.der().clone();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let server = ServerConfig::builder_with_provider(provider.clone()).with_safe_default_protocol_versions();
    let server = server.expect("the versions").with_no_client_auth();
    let server = server
        .with_single_cert(vec![certificate.clone()], key)
        .expect("both fit");
    let mut roots = RootCertStore::empty();
    roots.add(certificate).expect("a root");
    let client = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
    let client = client
        .expect("the versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = listener.local_addr().expect("an address");
    let bench = Bench::new();
    let (sender, receiver) = tokio::sync::watch::channel(Arc::new(server));
    tokio::spawn(serve(bench.console.clone(), listener, receiver, limits));
    Listening {
        bench,
        address,
        connector: TlsConnector::from(Arc::new(client)),
        _tls: sender,
    }
}

impl Listening {
    async fn connect(&self) -> TlsStream<TcpStream> {
        let connection = TcpStream::connect(self.address).await.expect("it listens");
        let name = ServerName::try_from(NAME).expect("a name");
        self.connector
            .connect(name, connection)
            .await
            .expect("it is the console")
    }

    /// Everything that comes until the connection ends.
    async fn says(&self, request: &str) -> String {
        let mut connection = self.connect().await;
        connection.write_all(request.as_bytes()).await.expect("sent");
        rest(&mut connection).await
    }
}

async fn rest(connection: &mut TlsStream<TcpStream>) -> String {
    let mut all = Vec::new();
    // One that is cut says no goodbye of TLS.
    let _cut = timeout(LONG, connection.read_to_end(&mut all))
        .await
        .expect("the connection ends");
    String::from_utf8_lossy(&all).into_owned()
}

fn cookies(browser: &Browser) -> String {
    let all: Vec<String> = browser
        .cookies
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    all.join("; ")
}

fn run(test: impl Future<Output = ()>) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    runtime.expect("a runtime").block_on(test);
}

#[test]
fn net_4_6_every_answer_has_the_strict_headers() {
    run(async {
        let console = listening(LIMITS).await;
        for path in [
            "/",
            "/assets/index-1.js",
            "/api/1/session",
            "/sign-in",
            "/signed-in",
            "/api/1/nothing",
        ] {
            let answer = console
                .says(&format!(
                    "GET {path} HTTP/1.1\r\nhost: {HOST}\r\nconnection: close\r\n\r\n"
                ))
                .await;
            let head = answer.split("\r\n\r\n").next().unwrap_or_default().to_lowercase();
            for header in [
                "content-security-policy: default-src 'none'; script-src 'self'; style-src 'self';",
                "require-trusted-types-for 'script'",
                "cross-origin-opener-policy: same-origin",
                "cross-origin-resource-policy: same-origin",
                "referrer-policy: no-referrer",
                "x-content-type-options: nosniff",
            ] {
                assert!(head.contains(header), "{path} without {header}: {head}");
            }
            assert!(
                !head.contains("unsafe-") && !head.contains("access-control-allow"),
                "{path}: {head}"
            );
            assert!(
                head.contains("cache-control: no-store") != path.starts_with("/assets/"),
                "{path}: {head}"
            );
        }
        let head = console
            .says(&format!("HEAD / HTTP/1.1\r\nhost: {HOST}\r\nconnection: close\r\n\r\n"))
            .await;
        assert!(head.starts_with("HTTP/1.1 200") && head.ends_with("\r\n\r\n"), "{head}");
    });
}

#[test]
fn adm_1_4_a_change_goes_through_a_connection_with_everything_that_it_needs_and_not_without() {
    run(async {
        let console = listening(LIMITS).await;
        let browser = console.bench.administrator();
        let order = |origin: &str| {
            let (cookies, token, order) = (cookies(&browser), &browser.token, support::order());
            format!(
                "POST /api/1/backups HTTP/1.1\r\nhost: {HOST}\r\norigin: {origin}\r\ncookie: {cookies}\r\nornis-session: {token}\r\nornis-order: {order}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            )
        };
        assert!(
            console
                .says(&order("https://data.acme.example:9443"))
                .await
                .starts_with("HTTP/1.1 403")
        );
        assert!(console.says(&order(ORIGIN)).await.starts_with("HTTP/1.1 202"));
        assert_eq!(console.bench.done(), ["startBackup"]);
    });
}

#[test]
fn adm_1_4_a_request_that_is_too_long_or_not_one_is_refused() {
    run(async {
        let console = listening(LIMITS).await;
        let long = "a".repeat(20_000);
        let many: String = (0..100).map(|number| format!("x-{number}: 1\r\n")).collect();
        let post = format!("POST /api/1/people HTTP/1.1\r\nhost: {HOST}\r\n");
        for (name, request, status) in [
            (
                "a long head",
                format!("GET / HTTP/1.1\r\nhost: {HOST}\r\nx: {long}\r\n\r\n"),
                "431",
            ),
            (
                "many headers",
                format!("GET / HTTP/1.1\r\nhost: {HOST}\r\n{many}\r\n"),
                "431",
            ),
            (
                "a long address",
                format!("GET /{long} HTTP/1.1\r\nhost: {HOST}\r\n\r\n"),
                "4",
            ),
            ("a long body", format!("{post}content-length: 70000\r\n\r\n"), "413"),
            (
                "a body in pieces",
                format!(
                    "{post}transfer-encoding: chunked\r\n\r\n11170\r\n{}\r\n0\r\n\r\n",
                    "a".repeat(70_000)
                ),
                "413",
            ),
            (
                "two lengths",
                format!("{post}content-length: 1\r\ncontent-length: 2\r\n\r\nab"),
                "400",
            ),
            (
                "the form of a proxy",
                format!("GET https://{HOST}/api/1/session HTTP/1.1\r\nhost: {HOST}\r\n\r\n"),
                "400",
            ),
            ("no request", "\u{1}\u{2}\r\n\r\n".to_owned(), "400"),
        ] {
            let answer = console.says(&request).await;
            assert!(
                answer.starts_with(&format!("HTTP/1.1 {status}")),
                "{name}: {}",
                answer.lines().next().unwrap_or_default()
            );
        }
    });
}

#[test]
fn adm_1_4_who_waits_loses_its_connection_and_the_console_goes_on() {
    run(async {
        let console = listening(LIMITS).await;
        let begun = std::time::Instant::now();
        // It greets and says nothing, says half a head, promises a body, and does not even greet.
        let mut silent = console.connect().await;
        let mut half = console.connect().await;
        half.write_all(b"GET / HTTP/1.1\r\nhost: ").await.expect("sent");
        let mut promised = console.connect().await;
        let promise = format!("POST /api/1/backups HTTP/1.1\r\nhost: {HOST}\r\ncontent-length: 9\r\n\r\n");
        promised.write_all(promise.as_bytes()).await.expect("sent");
        let mut without_tls = TcpStream::connect(console.address).await.expect("it listens");
        assert_eq!(rest(&mut silent).await, "");
        assert!(!rest(&mut half).await.contains("200"));
        assert!(rest(&mut promised).await.starts_with("HTTP/1.1 408"));
        let mut nothing = Vec::new();
        let _cut = timeout(LONG, without_tls.read_to_end(&mut nothing))
            .await
            .expect("it ends");
        assert!(begun.elapsed() < PATIENCE * 8, "{:?}", begun.elapsed());
        assert!(
            console
                .says(&format!("GET / HTTP/1.1\r\nhost: {HOST}\r\nconnection: close\r\n\r\n"))
                .await
                .contains(" 200 ")
        );
    });
}

#[test]
fn adm_1_4_one_address_has_so_many_connections_and_each_that_ends_gives_its_place() {
    run(async {
        let console = listening(Limits {
            patience: LONG,
            ..LIMITS
        })
        .await;
        let mut open = Vec::new();
        for _ in 0..LIMITS.of_one_address {
            open.push(console.connect().await);
        }
        let mut refused = TcpStream::connect(console.address)
            .await
            .expect("the system accepts it");
        let mut nothing = Vec::new();
        let _reset = timeout(LONG, refused.read_to_end(&mut nothing))
            .await
            .expect("it is closed at once");
        assert_eq!(nothing, b"");
        drop(open.pop());
        let request = format!("GET / HTTP/1.1\r\nhost: {HOST}\r\nconnection: close\r\n\r\n");
        let mut tried = 0;
        // Its place is free once the console reads the end of the one that left.
        let answer = loop {
            tried += 1;
            assert!(tried < 100, "the place is never given back");
            tokio::time::sleep(Duration::from_millis(20)).await;
            let connection = TcpStream::connect(console.address).await.expect("it listens");
            let name = ServerName::try_from(NAME).expect("a name");
            if let Ok(mut connection) = console.connector.connect(name, connection).await {
                connection.write_all(request.as_bytes()).await.expect("sent");
                break rest(&mut connection).await;
            }
        };
        assert!(answer.contains(" 200 "), "{answer}");
    });
}

#[test]
fn arc_3_3_case_9_the_events_of_a_task_tell_each_change_and_end_with_it() {
    run(async {
        let console = listening(Limits {
            patience: LONG,
            ..LIMITS
        })
        .await;
        let browser = console.bench.administrator();
        let program = console.bench.program.clone();
        program.state().tasks.insert(TASK.to_owned(), task("running"));
        let request = format!(
            "GET /api/1/tasks/{TASK}/events HTTP/1.1\r\nhost: {HOST}\r\ncookie: {}\r\nconnection: close\r\n\r\n",
            cookies(&browser)
        );
        let mut connection = console.connect().await;
        connection.write_all(request.as_bytes()).await.expect("sent");
        let mut heard = String::new();
        while !heard.contains("event: task") {
            let mut piece = [0; 1024];
            let read = timeout(LONG, connection.read(&mut piece))
                .await
                .expect("in time")
                .expect("open");
            heard += &String::from_utf8_lossy(&piece[..read]);
        }
        assert!(
            heard.contains("content-type: text/event-stream") && heard.contains(r#""state":"running""#),
            "{heard}"
        );
        // The browser is closed: the task goes on, and the page opened again shows it as it is.
        drop(connection);
        program.state().tasks.insert(TASK.to_owned(), task("finished"));
        let again = console.says(&request).await;
        assert_eq!(again.matches("event: task").count(), 1, "{again}");
        assert!(again.contains(r#""state":"finished""#), "{again}");
    });
}

#[test]
fn adm_1_4_the_events_end_with_the_session_and_with_the_role_and_are_no_use_of_it() {
    run(async {
        let console = listening(Limits {
            patience: LONG,
            ..LIMITS
        })
        .await;
        console
            .bench
            .program
            .state()
            .tasks
            .insert(TASK.to_owned(), task("running"));
        for how in ["lowered", "unused"] {
            let browser = console.bench.administrator();
            let request = format!(
                "GET /api/1/tasks/{TASK}/events HTTP/1.1\r\nhost: {HOST}\r\ncookie: {}\r\nconnection: close\r\n\r\n",
                cookies(&browser)
            );
            let mut connection = console.connect().await;
            connection.write_all(request.as_bytes()).await.expect("sent");
            let mut piece = [0; 2048];
            let _some = timeout(LONG, connection.read(&mut piece)).await.expect("in time");
            if how == "lowered" {
                console
                    .bench
                    .program
                    .state()
                    .roles
                    .insert("elena".to_owned(), Some(Vec::new()));
            } else {
                console.bench.clock.advance(ornis_console::WITHOUT_USE);
            }
            rest(&mut connection).await;
            console.bench.program.state().roles.clear();
        }
    });
}
