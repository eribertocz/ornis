//! The door of the outbound connections: the list of CFG-3, the proxy, and what it sends.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_configuration::{Configuration, Host};
use ornis_outbound::{Destination, Endpoint, Kind, List, NetworkFault, OtherHosts, Outbound, OutboundError};
use ornis_outbound::{Request, SimulatedNetwork, proxy_accepts, system_tls};
use ornis_random::{SystemRandomness, TaskIdentifier};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use std::io::ErrorKind;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

fn configuration(text: &str) -> Configuration {
    Configuration::parse(text.as_bytes()).expect("a valid configuration")
}

fn endpoint(host: &str, port: u16) -> Endpoint {
    Endpoint {
        host: Host::parse(host).expect("a host"),
        port,
    }
}

fn request(destination: Destination, host: &str, port: u16) -> Request {
    Request {
        destination,
        endpoint: endpoint(host, port),
        action: None,
    }
}

fn tls() -> Arc<ClientConfig> {
    system_tls().expect("the roots of the system")
}

fn simulated(text: &str, other: OtherHosts) -> (Outbound, SimulatedNetwork) {
    let network = SimulatedNetwork::default();
    let configuration = configuration(text);
    let list = List::new(&configuration, other);
    (
        Outbound::over(&configuration, list, tls(), Box::new(network.clone())),
        network,
    )
}

fn other_hosts() -> OtherHosts {
    OtherHosts {
        acme_authority: vec![endpoint("acme.example.com", 443)],
        dns_provider: vec![endpoint("dns.example.com", 53)],
        identity_provider: vec![endpoint("127.0.0.1", 1411)],
        time_stamps: vec![endpoint("one.example.com", 443), endpoint("two.example.com", 443)],
    }
}

const MAIL_AND_ISSUER: &str = "mail.server = 'mail.example.com:587'\nidentity.issuer = 'https://id.example.com/one'\n";

/// Run `test` to its end.
fn block_on<T>(test: impl Future<Output = T>) -> T {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build();
    runtime.expect("a runtime").block_on(test)
}

/// Run `test` to its end, with a clock that jumps to the next wait.
fn block_on_paused<T>(test: impl Future<Output = T>) -> T {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true).build();
    runtime.expect("a runtime").block_on(test)
}

#[test]
fn cfg_3_1_and_cfg_3_4_only_the_hosts_of_each_row_are_reached() {
    block_on(async {
        let (door, network) = simulated(MAIL_AND_ISSUER, other_hosts());
        let allowed = [
            (
                Destination::Table,
                vec![("api.github.com", 443), ("release-assets.githubusercontent.com", 443)],
            ),
            (
                Destination::ReleaseFiles,
                vec![("github.com", 443), ("objects.githubusercontent.com", 443)],
            ),
            (Destination::AcmeAuthority, vec![("acme.example.com", 443)]),
            (Destination::DnsProvider, vec![("dns.example.com", 53)]),
            (
                Destination::IdentityProvider,
                vec![("id.example.com", 443), ("127.0.0.1", 1411)],
            ),
            (
                Destination::TimeStamps,
                vec![("one.example.com", 443), ("two.example.com", 443)],
            ),
            (Destination::MailServer, vec![("mail.example.com", 587)]),
        ];
        let hosts: Vec<(&str, u16)> = allowed.iter().flat_map(|(_, hosts)| hosts.clone()).collect();
        for (destination, own) in &allowed {
            let github = matches!(destination, Destination::Table | Destination::ReleaseFiles);
            let others = [
                ("invented.example.com", 443),
                ("github.com.example.com", 443),
                ("github.com", 80),
            ];
            for (host, port) in hosts.iter().copied().chain(others) {
                let expected = own.contains(&(host, port))
                    || (github && port == 443 && host.contains("github") && !host.contains("example"));
                let opened = door.open(&request(*destination, host, port)).await;
                assert_eq!(opened.is_ok(), expected, "{destination:?} {host}:{port}");
                assert_eq!(network.opened().len(), usize::from(expected));
                if !expected {
                    assert_eq!(opened.err(), Some(OutboundError::NotAllowed));
                }
            }
        }
    });
}

#[test]
fn cfg_3_4_a_row_without_hosts_is_closed() {
    block_on(async {
        let (door, network) = simulated("", OtherHosts::default());
        let closed = [
            (Destination::AcmeAuthority, "acme.example.com", 443),
            (Destination::DnsProvider, "dns.example.com", 53),
            (Destination::IdentityProvider, "id.example.com", 443),
            (Destination::TimeStamps, "one.example.com", 443),
            (Destination::MailServer, "mail.example.com", 465),
        ];
        for (destination, host, port) in closed {
            let opened = door.open(&request(destination, host, port)).await;
            assert_eq!(opened.err(), Some(OutboundError::NotAllowed), "{destination:?}");
        }
        assert!(network.opened().is_empty());
    });
}

#[test]
fn cfg_3_1_a_chosen_row_is_closed_when_the_administrator_turns_it_off() {
    block_on(async {
        let text = "connections.version_check = false\nupgrades.security_at_night = false\n";
        let (door, network) = simulated(text, OtherHosts::default());
        let table = request(Destination::Table, "github.com", 443);
        assert_eq!(door.open(&table).await.err(), Some(OutboundError::NotAllowed));
        let mut files = request(Destination::ReleaseFiles, "github.com", 443);
        assert_eq!(door.open(&files).await.err(), Some(OutboundError::NotAllowed));
        assert!(network.opened().is_empty());
        files.action = TaskIdentifier::draw(&SystemRandomness).ok();
        assert!(door.open(&files).await.is_ok());
    });
}

#[test]
fn exp_6_1_case_6_with_every_offer_declined_only_an_always_row_is_open() {
    let text = "connections.version_check = false\nupgrades.security_at_night = false\nidentity.issuer = 'https://id.example.com'\n";
    let list = List::new(&configuration(text), OtherHosts::default());
    for destination in Destination::ALL {
        let hosts = ["github.com", "api.github.com", "id.example.com", "mail.example.com"];
        let open = hosts.iter().any(|host| list.allows(&request(destination, host, 443)));
        assert_eq!(open, destination.kind() == Kind::Always, "{destination:?}");
    }
}

/// Run both futures at once, to the end of both.
async fn both<A, B>(one: impl Future<Output = A>, other: impl Future<Output = B>) -> (A, B) {
    let (mut one, mut other) = (std::pin::pin!(one), std::pin::pin!(other));
    let (mut first, mut second) = (None, None);
    std::future::poll_fn(|context| {
        if first.is_none()
            && let Poll::Ready(value) = one.as_mut().poll(context)
        {
            first = Some(value);
        }
        if second.is_none()
            && let Poll::Ready(value) = other.as_mut().poll(context)
        {
            second = Some(value);
        }
        match (first.take(), second.take()) {
            (Some(one), Some(other)) => Poll::Ready((one, other)),
            (one, other) => {
                (first, second) = (one, other);
                Poll::Pending
            }
        }
    })
    .await
}

/// What every network behind the door keeps: the bytes go both ways, whole.
async fn conformance(door: &Outbound, allowed: &Request, far: impl Future<Output = String>) {
    let near = async {
        let mut stream = door.open(allowed).await.expect("opened");
        stream.write_all(b"question\n").await.expect("written");
        stream.flush().await.expect("written");
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await.expect("read");
        answer
    };
    assert_eq!(both(near, far).await, ("answer".to_owned(), "question\n".to_owned()));
}

/// The far end of a connection: it reads the question and answers.
async fn answer(mut stream: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin) -> String {
    let mut question = vec![0; 9];
    stream.read_exact(&mut question).await.expect("read");
    stream.write_all(b"answer").await.expect("written");
    stream.shutdown().await.expect("ended");
    String::from_utf8(question).expect("text")
}

/// The other end of the only connection of a simulated network, once it is open.
async fn far_end(network: &SimulatedNetwork) -> (Endpoint, DuplexStream) {
    loop {
        if let Some(opened) = network.opened().pop() {
            return opened;
        }
        tokio::task::yield_now().await;
    }
}

#[test]
fn arc_2_2_every_network_passes_the_same_suite() {
    block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let configuration = configuration(&format!("mail.server = '127.0.0.1:{port}'"));
        let allowed = request(Destination::MailServer, "127.0.0.1", port);
        let list = || List::new(&configuration, OtherHosts::default());

        let real = Outbound::new(&configuration, list(), tls());
        let far = async { answer(listener.accept().await.expect("a connection").0).await };
        conformance(&real, &allowed, far).await;

        let network = SimulatedNetwork::default();
        let door = Outbound::over(&configuration, list(), tls(), Box::new(network.clone()));
        conformance(&door, &allowed, async { answer(far_end(&network).await.1).await }).await;

        drop(listener);
        assert!(matches!(
            real.open(&allowed).await.err(),
            Some(OutboundError::Failed(_))
        ));
    });
}

#[test]
fn arc_4_4_a_network_that_refuses_or_waits_is_an_error() {
    block_on_paused(async {
        let (door, network) = simulated("", OtherHosts::default());
        let allowed = request(Destination::Table, "github.com", 443);
        let wait = |seconds| Some(NetworkFault::Delay(Duration::from_secs(seconds)));
        network.faults([Some(NetworkFault::Refuse), wait(31), wait(29)]);
        let failed = |kind| Some(OutboundError::Failed(kind));
        assert_eq!(door.open(&allowed).await.err(), failed(ErrorKind::ConnectionRefused));
        assert_eq!(door.open(&allowed).await.err(), failed(ErrorKind::TimedOut));
        assert!(door.open(&allowed).await.is_ok());
    });
}

/// The certificate of an invented proxy: what it presents, and a door that trusts it alone.
fn proxy_tls() -> (TlsAcceptor, Arc<ClientConfig>) {
    let made = rcgen::generate_simple_self_signed(vec!["proxy.example.com".into()]).expect("a certificate");
    let certificate = made.cert.der().clone();
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()));
    let provider = || Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let server = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(vec![certificate.clone()], key)
        .expect("a certificate and its key");
    let mut roots = RootCertStore::empty();
    roots.add(certificate).expect("a root");
    let client = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    (TlsAcceptor::from(Arc::new(server)), Arc::new(client))
}

/// What a proxy that answers `head` receives, and what the door gives.
async fn through_a_proxy(head: &str, trusted: bool) -> (Option<String>, Result<String, OutboundError>) {
    let (acceptor, client) = proxy_tls();
    let network = SimulatedNetwork::default();
    let configuration = configuration("network.proxy = 'https://proxy.example.com:3128'");
    let list = List::new(&configuration, OtherHosts::default());
    let tls = if trusted { client } else { tls() };
    let door = Outbound::over(&configuration, list, tls, Box::new(network.clone()));
    let near = async {
        let mut stream = door.open(&request(Destination::Table, "github.com", 443)).await?;
        let mut rest = String::new();
        stream.read_to_string(&mut rest).await.expect("read");
        Ok(rest)
    };
    let far = async {
        let (reached, stream) = far_end(&network).await;
        assert_eq!(reached.to_string(), "proxy.example.com:3128");
        let mut stream = acceptor.accept(stream).await.ok()?;
        let mut asked = Vec::new();
        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(stream.read_u8().await.ok()?);
        }
        stream.write_all(head.as_bytes()).await.expect("written");
        stream.shutdown().await.expect("ended");
        Some(String::from_utf8(asked).expect("text"))
    };
    let (near, far) = both(near, far).await;
    (far, near)
}

#[test]
fn cfg_3_2_and_cfg_3_3_every_connection_goes_through_the_proxy_and_names_only_the_host() {
    block_on(async {
        let (asked, given) = through_a_proxy(
            "HTTP/1.1 200 Connection established\r\nVia: x\r\n\r\nfrom the host",
            true,
        )
        .await;
        let expected = "CONNECT github.com:443 HTTP/1.1\r\nHost: github.com:443\r\n\r\n";
        assert_eq!(
            (asked.as_deref(), given),
            (Some(expected), Ok("from the host".to_owned()))
        );
    });
}

#[test]
fn cfg_3_2_a_proxy_that_refuses_or_is_not_trusted_gives_no_connection() {
    block_on(async {
        for head in [
            "HTTP/1.1 407 Proxy Authentication Required\r\n\r\n",
            "garbage\r\n\r\n",
            "HTTP/1.1 200",
        ] {
            let (_, given) = through_a_proxy(head, true).await;
            assert!(matches!(given, Err(OutboundError::Failed(_))), "{head}");
        }
        let endless = "HTTP/1.1 200 OK\r\nX: ".to_owned() + &"x".repeat(9_000);
        assert_eq!(
            through_a_proxy(&endless, true).await.1,
            Err(OutboundError::Failed(ErrorKind::InvalidData))
        );
        let (asked, given) = through_a_proxy("HTTP/1.1 200 OK\r\n\r\n", false).await;
        assert_eq!(asked, None);
        assert!(matches!(given, Err(OutboundError::Failed(_))));
    });
}

#[test]
fn cfg_3_3_the_door_sends_nothing_of_its_own() {
    block_on(async {
        let (door, network) = simulated("", OtherHosts::default());
        drop(
            door.open(&request(Destination::Table, "github.com", 443))
                .await
                .expect("opened"),
        );
        let (_, mut far) = far_end(&network).await;
        let mut received = Vec::new();
        far.read_to_end(&mut received).await.expect("read");
        assert_eq!(received, b"");
    });
}

#[test]
fn cfg_3_2_the_answer_of_a_proxy_is_read_strictly() {
    for (answer, accepted) in [
        ("HTTP/1.1 200 OK\r\n\r\n", true),
        ("HTTP/1.0 204\r\n\r\n", true),
        ("HTTP/1.1 302 Found\r\n\r\n", false),
        ("HTTP/1.1 20 OK\r\n\r\n", false),
        ("HTTP/1.1 2000 OK\r\n\r\n", false),
        ("HTTP/2 200\r\n\r\n", false),
        ("", false),
    ] {
        assert_eq!(proxy_accepts(answer.as_bytes()), accepted, "{answer:?}");
    }
}
