//! A company provider behind the door of the outbound connections (IDP-2.1): what the network answers is
//! hostile here.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis::identity::{CompanyAdministrators, ProviderElsewhere};
use ornis::network::Change;
use ornis_clock::SystemMonotonic;
use ornis_configuration::Configuration;
use ornis_durable::SimulatedDisk;
use ornis_findings::Code;
use ornis_identity::exchange::Answer;
use ornis_identity::{Discovered, NotRecognized, recognize};
use ornis_notices::Cause;
use ornis_outbound::{Connecting, List, Network, Outbound, Resolving, Stream, system_tls, tls_of_roots};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, ServerConfig, ServerConnection, StreamOwned};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

const NAME: &str = "login.example.com";
const ISSUER: &str = "https://login.example.com";

/// The answers of the names, one after the other, and the port of this computer behind every address.
#[derive(Clone)]
struct Names {
    answers: Arc<Mutex<VecDeque<IpAddr>>>,
    connected: Arc<Mutex<Vec<IpAddr>>>,
    server: SocketAddr,
}

impl Network for Names {
    fn resolve<'a>(&'a self, _name: &'a str, port: u16) -> Resolving<'a> {
        Box::pin(async move {
            let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
            let public = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 9));
            Ok(vec![SocketAddr::new(answers.pop_front().unwrap_or(public), port)])
        })
    }

    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        self.connected
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(address.ip());
        Box::pin(async move {
            let stream = tokio::net::TcpStream::connect(self.server).await?;
            Ok(Box::new(stream) as Box<dyn Stream>)
        })
    }
}

/// What the server answers to a path.
type Script = fn(&str) -> Vec<u8>;

fn text(status: &str, headers: &str, body: &str) -> Vec<u8> {
    let length = body.len();
    format!("HTTP/1.1 {status}\r\n{headers}content-length: {length}\r\n\r\n{body}").into_bytes()
}

fn right(path: &str) -> Vec<u8> {
    let body = if path == "/keys" {
        // The public key of RFC 7515, A.3.
        r#"{"keys":[{"kty":"EC","crv":"P-256","kid":"one","x":"f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU","y":"x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0"}]}"#.to_owned()
    } else {
        format!(
            r#"{{"issuer":"{ISSUER}","authorization_endpoint":"{ISSUER}/a","token_endpoint":"{ISSUER}/t","jwks_uri":"{ISSUER}/keys","response_types_supported":["code"],"subject_types_supported":["public"],"id_token_signing_alg_values_supported":["ES256"]}}"#
        )
    };
    text("200 OK", "", &body)
}

/// A server on this computer that proves it is [`NAME`], and what trusts it.
fn server(script: Script) -> (SocketAddr, Arc<ClientConfig>) {
    let made = rcgen::generate_simple_self_signed(vec![NAME.to_owned()]).expect("a certificate");
    let certificate = made.cert.der().to_vec();
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()));
    let chain = vec![made.cert.der().clone()];
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("versions");
    let tls = Arc::new(
        tls.with_no_client_auth()
            .with_single_cert(chain, key)
            .expect("a server"),
    );
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let address = listener.local_addr().expect("an address");
    // It ends with the program of the test.
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = StreamOwned::new(ServerConnection::new(tls.clone()).expect("a connection"), stream);
            let mut head = [0; 4096];
            let read = stream.read(&mut head).unwrap_or(0);
            let head = String::from_utf8_lossy(&head[..read]).into_owned();
            let path = head.split(' ').nth(1).unwrap_or_default();
            // The other end may leave before the end of an answer that is too long.
            let _left = stream.write_all(&script(path)).and_then(|()| stream.flush());
        }
    });
    (address, tls_of_roots(&[certificate]).expect("roots"))
}

/// The recognition at [`ISSUER`], whose name has these `answers`, and the addresses that were connected.
fn recognized(script: Script, answers: &[&str]) -> (Result<Discovered, NotRecognized>, Vec<IpAddr>) {
    let (server, tls) = server(script);
    let answers = answers
        .iter()
        .map(|address| address.parse().expect("an address"))
        .collect();
    let names = Names {
        answers: Arc::new(Mutex::new(answers)),
        connected: Arc::default(),
        server,
    };
    let network = names.clone();
    let door = move |other| {
        let configuration = Configuration::parse(b"").expect("empty");
        let list = List::new(&configuration, other);
        let clock = Arc::new(SystemMonotonic::new());
        Outbound::over(
            &configuration,
            list,
            system_tls().expect("roots"),
            Box::new(network.clone()),
            clock,
        )
    };
    let way = ProviderElsewhere::new(Box::new(door), tls).expect("a way");
    let result = recognize(&way, ISSUER);
    let connected = names.connected.lock().unwrap_or_else(PoisonError::into_inner).clone();
    (result, connected)
}

fn code(script: Script, answers: &[&str]) -> Code {
    recognized(script, answers).0.expect_err("refused").code()
}

#[test]
fn idp_2_2_case_1_a_provider_is_recognized_through_the_door() {
    let (found, connected) = recognized(right, &[]);
    assert_eq!(found.expect("recognized").issuer, ISSUER);
    assert_eq!(connected.len(), 2, "the document and the keys");
}

#[test]
fn idp_2_1_case_4b_the_second_answer_of_the_names_is_this_computer() {
    for refused in ["127.0.0.1", "169.254.169.254", "::ffff:127.0.0.1", "fe80::1", "0.0.0.0"] {
        let (found, connected) = recognized(right, &["203.0.113.9", refused]);
        assert_eq!(
            found.expect_err("refused").code(),
            Code::ProviderAddressRefused,
            "{refused}"
        );
        // It connects to the address that it checked, and to no other.
        assert_eq!(connected, ["203.0.113.9".parse::<IpAddr>().expect("an address")]);
    }
}

#[test]
fn idp_2_1_case_4b_a_redirect_and_a_body_of_a_hundred_megabytes_are_no_provider() {
    let moved: Script = |_| text("302 Found", "location: https://login.example.com/real\r\n", "");
    assert_eq!(code(moved, &[]), Code::NotOidc);
    let long: Script = |_| {
        let mut answer = b"HTTP/1.1 200 OK\r\ncontent-length: 104857600\r\n\r\n".to_vec();
        answer.resize(104_857_600, b' ');
        answer
    };
    assert_eq!(code(long, &[]), Code::NotOidc);
}

/// An answer says nothing of what it holds in a log.
#[test]
fn eng_1_15_an_answer_is_not_written() {
    let answer = Answer {
        status: 200,
        headers: vec![("set-cookie".to_owned(), "hidden".to_owned())],
        body: b"hidden".to_vec(),
    };
    assert!(!format!("{answer:?}").contains("hidden"));
}

/// The company path: `ornis` knows only that nobody of the group signed in here for a long time.
#[test]
fn acs_5_3_nobody_of_the_company_who_signs_in_is_a_severe_notice() {
    const DAY: Duration = Duration::from_secs(86_400);
    let begins = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    let disk = Arc::new(SimulatedDisk::new());
    let open = || CompanyAdministrators::open(disk.clone()).expect("the file");
    let is_severe = |after: u32| match open().look(begins + DAY * after) {
        Some(Change::Found(Cause::NoAdministrator)) => Some(true),
        Some(Change::Solved(Cause::NoAdministrator)) => Some(false),
        _ => None,
    };
    assert_eq!(is_severe(400), None, "nobody signed in yet: nothing is known");
    open().signed_in(begins).expect("kept");
    assert_eq!([89, 90, 91].map(is_severe), [Some(false), Some(true), Some(true)]);
    open().group_is_empty(begins + DAY).expect("kept");
    assert_eq!(is_severe(2), Some(true));
    open().signed_in(begins + DAY * 3).expect("kept");
    assert_eq!(is_severe(4), Some(false));
}
