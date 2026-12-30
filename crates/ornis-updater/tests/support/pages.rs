//! A server of pages over TLS, for real browsers: each connection has a thread of its own, because a browser opens spare
//! ones that say nothing for a while, and everything that happens is written with its time.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection, Stream};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long a connection may say nothing.
const SILENCE: Duration = Duration::from_secs(120);
/// The most bytes of a request.
const LONGEST_REQUEST: usize = 64 * 1024;

/// What the server says, one line for each connection, handshake and page. Its copies are the same.
#[derive(Clone)]
struct Said {
    began: Instant,
    lines: Arc<Mutex<Vec<String>>>,
}

impl Said {
    fn say(&self, line: &str) {
        let line = format!("{:>6} ms {line}", self.began.elapsed().as_millis());
        self.lines.lock().unwrap_or_else(PoisonError::into_inner).push(line);
    }
}

/// The server, which ends with the program of the test.
pub struct Pages {
    pub address: SocketAddr,
    said: Said,
}

impl Pages {
    /// Serve at `port` of this computer, any free one for 0, with the certificates `chain` and the `key` in PEM.
    pub fn serve(port: u16, chain: &str, key: &str) -> Self {
        let chain: Result<Vec<_>, _> = CertificateDer::pem_slice_iter(chain.as_bytes()).collect();
        let key = PrivateKeyDer::from_pem_slice(key.as_bytes()).expect("a key");
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
        let tls = tls.expect("versions").with_no_client_auth();
        let tls = Arc::new(
            tls.with_single_cert(chain.expect("certificates"), key)
                .expect("a server"),
        );
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let said = Said {
            began: Instant::now(),
            lines: Arc::default(),
        };
        let own = said.clone();
        std::thread::spawn(move || {
            for (number, connection) in listener.incoming().flatten().enumerate() {
                let (tls, said) = (tls.clone(), own.clone());
                std::thread::spawn(move || {
                    said.say(&format!("connection {number}"));
                    let ended = attend(connection, tls, number, &said);
                    let ended = ended.map_or_else(|error| error.to_string(), |()| "whole".to_owned());
                    said.say(&format!("end {number}: {ended}"));
                });
            }
        });
        Self {
            address: (Ipv4Addr::LOCALHOST, port).into(),
            said,
        }
    }

    /// Say `line` between what the server says, with its time.
    pub fn note(&self, line: &str) {
        self.said.say(line);
    }

    /// Everything that it said.
    pub fn said(&self) -> Vec<String> {
        self.said.lines.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Whether somebody asked for the page `page`, which only who trusts its certificate does.
    pub fn was_asked_for(&self, page: &str) -> bool {
        let end = format!(" /{page}");
        self.said()
            .iter()
            .any(|line| line.contains(": page") && line.ends_with(&end))
    }
}

/// Do the handshake of the connection `number`, and answer its one request.
fn attend(mut connection: TcpStream, tls: Arc<ServerConfig>, number: usize, said: &Said) -> std::io::Result<()> {
    connection.set_read_timeout(Some(SILENCE))?;
    let mut session = ServerConnection::new(tls).map_err(std::io::Error::other)?;
    while session.is_handshaking() {
        session.complete_io(&mut connection)?;
    }
    said.say(&format!("handshake {number}"));
    let mut stream = Stream::new(&mut session, &mut connection);
    let (mut request, mut piece) = (Vec::new(), [0; 4096]);
    while !request.windows(4).any(|end| end == b"\r\n\r\n") {
        let read = stream.read(&mut piece)?;
        if read == 0 || request.len() > LONGEST_REQUEST {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        request.extend_from_slice(&piece[..read]);
    }
    let request = String::from_utf8_lossy(&request);
    let path = request.split(' ').nth(1).unwrap_or_default();
    said.say(&format!("{number}: page {path}"));
    stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")?;
    session.send_close_notify();
    session.complete_io(&mut connection).map(drop)
}
