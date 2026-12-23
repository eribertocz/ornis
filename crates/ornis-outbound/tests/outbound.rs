//! The door of the outbound connections: the list of CFG-3, the proxy, and what it sends.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

use ornis_clock::Monotonic;
use ornis_configuration::{Configuration, Host};
use ornis_outbound::{Destination, Endpoint, Kind, List, NetworkFault, OtherHosts, Outbound, OutboundError};
use ornis_outbound::{Request, SIMULATED_ADDRESS, SimulatedNetwork, proxy_accepts, system_tls};
use ornis_random::{SystemRandomness, TaskIdentifier};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, RootCertStore, ServerConfig};
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, DuplexStream};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

/// The clock of the timers of `tokio`, which a test may stop and move.
struct TimerClock(tokio::time::Instant);

impl TimerClock {
    fn new() -> Self {
        Self(tokio::time::Instant::now())
    }
}

impl Monotonic for TimerClock {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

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
        Outbound::over(
            &configuration,
            list,
            tls(),
            Box::new(network.clone()),
            Arc::new(TimerClock::new()),
        ),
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

const PROXY: &str = "network.proxy = 'https://proxy.example.com:3128'\n";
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
                // Another port of a host of the list is another program.
                ("mail.example.com", 25),
                ("id.example.com", 8443),
                ("127.0.0.1", 1412),
                ("acme.example.com", 80),
                ("dns.example.com", 443),
                ("one.example.com", 80),
                ("two.example.com", 8443),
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
async fn far_end(network: &SimulatedNetwork) -> (SocketAddr, DuplexStream) {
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
        let door = Outbound::over(
            &configuration,
            list(),
            tls(),
            Box::new(network.clone()),
            Arc::new(TimerClock::new()),
        );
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
async fn through_a_proxy(
    head: &str,
    trusted: bool,
    allowed: &Request,
) -> (Option<String>, Result<String, OutboundError>) {
    let (acceptor, client) = proxy_tls();
    let network = SimulatedNetwork::default();
    let configuration = configuration(&format!("{PROXY}{MAIL_AND_ISSUER}"));
    let list = List::new(&configuration, other_hosts());
    let tls = if trusted { client } else { tls() };
    let door = Outbound::over(
        &configuration,
        list,
        tls,
        Box::new(network.clone()),
        Arc::new(TimerClock::new()),
    );
    let near = async {
        let mut stream = door.open(allowed).await?;
        let mut rest = String::new();
        stream.read_to_string(&mut rest).await.expect("read");
        Ok(rest)
    };
    let far = async {
        let (reached, stream) = far_end(&network).await;
        assert_eq!(reached, SocketAddr::new(SIMULATED_ADDRESS, 3128));
        assert_eq!(network.resolved(), ["proxy.example.com"]);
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
fn cfg_3_2_cfg_3_3_and_cfg_3_6_every_connection_goes_through_the_proxy_and_names_only_the_host() {
    block_on(async {
        let head = "HTTP/1.1 200 Connection established\r\nVia: x\r\n\r\nfrom the host";
        for (destination, host, port) in [
            (Destination::Table, "github.com", 443),
            (Destination::MailServer, "mail.example.com", 587),
            (Destination::DnsProvider, "dns.example.com", 53),
        ] {
            let (asked, given) = through_a_proxy(head, true, &request(destination, host, port)).await;
            let expected = format!("CONNECT {host}:{port} HTTP/1.1\r\nHost: {host}:{port}\r\n\r\n");
            assert_eq!((asked, given), (Some(expected), Ok("from the host".to_owned())));
        }
    });
}

#[test]
fn cfg_3_2_a_proxy_that_refuses_or_is_not_trusted_gives_no_connection() {
    block_on(async {
        let table = request(Destination::Table, "github.com", 443);
        for head in [
            "HTTP/1.1 407 Proxy Authentication Required\r\n\r\n",
            "garbage\r\n\r\n",
            "HTTP/1.1 200",
        ] {
            let (_, given) = through_a_proxy(head, true, &table).await;
            assert!(matches!(given, Err(OutboundError::Failed(_))), "{head}");
        }
        let endless = "HTTP/1.1 200 OK\r\nX: ".to_owned() + &"x".repeat(9_000);
        assert_eq!(
            through_a_proxy(&endless, true, &table).await.1,
            Err(OutboundError::Failed(ErrorKind::InvalidData))
        );
        let (asked, given) = through_a_proxy("HTTP/1.1 200 OK\r\n\r\n", false, &table).await;
        assert_eq!(asked, None);
        assert!(matches!(given, Err(OutboundError::Failed(_))));
    });
}

fn address(text: &str) -> IpAddr {
    text.parse().expect("an address")
}

/// The condition of IDP-2.1, in short.
fn is_outside(address: IpAddr) -> bool {
    !address.is_loopback()
}

#[test]
fn cfg_3_5_the_connection_goes_to_the_address_that_was_checked() {
    block_on(async {
        let (door, network) = simulated(MAIL_AND_ISSUER, OtherHosts::default());
        let provider = request(Destination::IdentityProvider, "id.example.com", 443);
        let (outside, inside) = (address("198.51.100.7"), address("127.0.0.1"));
        // The second answer would be another: the name is resolved once.
        network.answers("id.example.com", [vec![outside], vec![inside]]);
        assert!(door.open_if(&provider, &is_outside).await.is_ok());
        assert_eq!(network.resolved(), ["id.example.com"]);
        assert_eq!(network.opened()[0].0, SocketAddr::new(outside, 443));

        let mapped = address("::ffff:127.0.0.1");
        for answer in [vec![inside], vec![outside, inside], vec![mapped]] {
            network.answers("id.example.com", [answer]);
            let refused = door.open_if(&provider, &is_outside).await;
            assert_eq!(refused.err(), Some(OutboundError::AddressRefused));
            assert!(network.opened().is_empty());
        }
        // Without a condition, every address is tried in its order.
        network.answers("id.example.com", [vec![inside, outside]]);
        network.faults([Some(NetworkFault::Refuse)]);
        assert!(door.open(&provider).await.is_ok());
        assert_eq!(network.opened()[0].0.ip(), outside);
        network.answers("id.example.com", [vec![]]);
        let unknown = Some(OutboundError::Failed(ErrorKind::NotFound));
        assert_eq!(door.open(&provider).await.err(), unknown);
    });
}

#[test]
fn cfg_3_5_with_a_proxy_the_name_is_checked_as_this_computer_resolves_it() {
    block_on(async {
        let text = format!("{PROXY}{MAIL_AND_ISSUER}");
        let (door, network) = simulated(&text, OtherHosts::default());
        let provider = request(Destination::IdentityProvider, "id.example.com", 443);
        network.answers("id.example.com", [vec![address("127.0.0.1")]]);
        let refused = door.open_if(&provider, &is_outside).await;
        assert_eq!(refused.err(), Some(OutboundError::AddressRefused));
        assert!(network.opened().is_empty());
        network.answers("id.example.com", [vec![address("198.51.100.7")]]);
        network.resolved();
        // The proxy is reached; here nobody answers as one.
        let near = door.open_if(&provider, &is_outside);
        let far = async { drop(far_end(&network).await.1) };
        assert!(both(near, far).await.0.is_err());
        assert_eq!(network.resolved(), ["id.example.com", "proxy.example.com"]);
    });
}

/// A door behind a proxy that may reach these `hosts`.
fn behind_a_proxy(hosts: &[&str]) -> (Outbound, SimulatedNetwork) {
    let other = OtherHosts {
        identity_provider: hosts.iter().map(|host| endpoint(host, 1411)).collect(),
        ..OtherHosts::default()
    };
    simulated(PROXY, other)
}

#[test]
fn cfg_3_6_and_cfg_3_7_a_host_written_as_loopback_is_reached_without_the_proxy() {
    block_on(async {
        let hosts = [
            ("127.0.0.1", "127.0.0.1"),
            ("127.0.0.2", "127.0.0.2"),
            ("[::1]", "::1"),
            ("[::ffff:127.0.0.1]", "::ffff:127.0.0.1"),
            ("localhost", "127.0.0.1"),
            ("LOCALHOST", "127.0.0.1"),
            ("id.localhost", "127.0.0.1"),
        ];
        let (door, network) = behind_a_proxy(&hosts.map(|(host, _)| host));
        // What a server answers for these names is never asked.
        for name in ["localhost", "id.localhost"] {
            network.answers(name, [vec![address("198.51.100.7")]]);
        }
        for (host, reached) in hosts {
            let provider = request(Destination::IdentityProvider, host, 1411);
            assert!(door.open(&provider).await.is_ok(), "{host}");
            assert_eq!(network.opened()[0].0, SocketAddr::new(address(reached), 1411), "{host}");
            assert_eq!(network.resolved(), Vec::<String>::new(), "{host}");
            let refused = door.open_if(&provider, &is_outside).await;
            assert_eq!(refused.err(), Some(OutboundError::AddressRefused), "{host}");
        }
        // The provider may listen on one of the two addresses alone.
        network.faults([Some(NetworkFault::Refuse)]);
        let provider = request(Destination::IdentityProvider, "localhost", 1411);
        assert!(door.open(&provider).await.is_ok());
        assert_eq!(network.opened()[0].0.ip(), address("::1"));
    });
}

#[test]
fn cfg_3_7_what_a_name_resolves_to_never_avoids_the_proxy() {
    block_on(async {
        let hosts = ["id.example.com", "localhost.example.com", "notlocalhost"];
        let (door, network) = behind_a_proxy(&hosts);
        for host in hosts {
            network.answers(host, [vec![address("127.0.0.1")]]);
            let provider = request(Destination::IdentityProvider, host, 1411);
            let any = |_: IpAddr| true;
            for conditioned in [false, true] {
                let near = async {
                    let opening = if conditioned {
                        door.open_if(&provider, &any)
                    } else {
                        door.open(&provider)
                    };
                    opening.await.is_ok()
                };
                let far = async { far_end(&network).await.0 };
                let (opened, reached) = both(near, far).await;
                assert!(!opened, "here nobody answers as a proxy");
                assert_eq!(reached, SocketAddr::new(SIMULATED_ADDRESS, 3128), "{host}");
                let mut resolved = vec!["proxy.example.com"];
                if conditioned {
                    resolved.insert(0, host);
                }
                assert_eq!(network.resolved(), resolved, "{host}");
            }
        }
    });
}

#[test]
fn arc_4_4_an_address_that_never_answers_leaves_time_for_the_next() {
    block_on_paused(async {
        let (door, network) = simulated("", OtherHosts::default());
        let allowed = request(Destination::Table, "github.com", 443);
        let addresses = ["198.51.100.7", "198.51.100.8", "198.51.100.9"].map(address);
        network.answers("github.com", [addresses.into()]);
        let never = Some(NetworkFault::Delay(Duration::from_secs(3_600)));
        network.faults([never, never, None]);
        assert!(door.open(&allowed).await.is_ok());
        assert_eq!(network.opened()[0].0.ip(), addresses[2]);
        network.faults([never, never, never]);
        let timed_out = Some(OutboundError::Failed(ErrorKind::TimedOut));
        assert_eq!(door.open(&allowed).await.err(), timed_out);
    });
}

#[test]
fn arc_4_4_the_time_that_an_address_did_not_use_is_for_the_next_ones() {
    block_on_paused(async {
        let after = |seconds| Some(NetworkFault::Delay(Duration::from_secs(seconds)));
        let refused = Some(NetworkFault::Refuse);
        let (three, two) = (
            ["198.51.100.7", "198.51.100.8", "198.51.100.9"],
            ["198.51.100.7", "198.51.100.8"],
        );
        // Of 30 s: all of it after a refusal; a half each of what a refusal left; and the first
        // that never answers takes only its part.
        for (addresses, faults, reached) in [
            (&two[..], &[refused, after(16)][..], Some(1)),
            (&two, &[refused, after(29)], Some(1)),
            (&two, &[refused, after(31)], None),
            (&three, &[refused, after(14), None], Some(1)),
            (&three, &[refused, after(16), after(14)], Some(2)),
            (&three, &[refused, refused, after(29)], Some(2)),
            (&two, &[after(16), after(14)], Some(1)),
            (&two, &[after(16), after(16)], None),
        ] {
            let (door, network) = simulated("", OtherHosts::default());
            let allowed = request(Destination::Table, "github.com", 443);
            network.answers("github.com", [addresses.iter().copied().map(address).collect()]);
            network.faults(faults.iter().copied());
            let opened = door.open(&allowed).await;
            let timed_out = Some(OutboundError::Failed(ErrorKind::TimedOut));
            assert_eq!(
                opened.err(),
                if reached.is_some() { None } else { timed_out },
                "{faults:?}"
            );
            let last = network.opened().last().map(|(reached, _)| reached.ip());
            assert_eq!(
                last,
                reached.map(|position: usize| address(addresses[position])),
                "{faults:?}"
            );
        }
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
