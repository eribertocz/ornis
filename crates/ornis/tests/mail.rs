//! The mail server of the customer behind the door of the outbound connections (CFG-2, CFG-3, row 7), over real
//! TLS on this computer.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

use ornis::mail_way::{MailWay, mail_of};
use ornis_clock::{SystemClock, SystemMonotonic};
use ornis_configuration::Configuration;
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_notices::{Letter, Mail, MailError, Person};
use ornis_outbound::{Connecting, List, Network, OtherHosts, Outbound, Resolving, Stream, system_tls, tls_of_roots};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

const NAME: &str = "mail.example.com";

/// Every name is this computer, at the port of the server of the test.
struct Here {
    server: SocketAddr,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Network for Here {
    fn resolve<'a>(&'a self, name: &'a str, port: u16) -> Resolving<'a> {
        self.asked.lock().expect("no panic").push(format!("{name}:{port}"));
        Box::pin(async { Ok(vec![self.server]) })
    }

    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        Box::pin(async move {
            let stream = tokio::net::TcpStream::connect(address).await?;
            Ok(Box::new(stream) as Box<dyn Stream>)
        })
    }
}

fn converse(stream: impl std::io::Read + Write, heard: &std::sync::mpsc::Sender<String>) -> std::io::Result<()> {
    let mut stream = BufReader::new(stream);
    stream.get_mut().write_all(b"220 mail.example.com\r\n")?;
    let mut is_text = false;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let line = line.trim_end().to_owned();
        let _nobody_listens = heard.send(line.clone());
        let answer = match line.as_str() {
            "." => {
                is_text = false;
                "250 kept\r\n"
            }
            _ if is_text => continue,
            "DATA" => {
                is_text = true;
                "354 go on\r\n"
            }
            "QUIT" => "221 bye\r\n",
            line if line.starts_with("EHLO") => "250-mail.example.com\r\n250 AUTH PLAIN\r\n",
            line if line.starts_with("AUTH") => "235 welcome\r\n",
            _ => "250 ok\r\n",
        };
        stream.get_mut().write_all(answer.as_bytes())?;
        stream.get_mut().flush()?;
    }
}

/// A mail server that proves it is `name`; its root, and what it hears.
fn server(name: &str) -> (SocketAddr, Vec<u8>, Receiver<String>) {
    let made = rcgen::generate_simple_self_signed(vec![name.to_owned()]).expect("a certificate");
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()));
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
    let tls = tls.expect("versions").with_no_client_auth();
    let tls = Arc::new(
        tls.with_single_cert(vec![made.cert.der().clone()], key)
            .expect("a server"),
    );
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let address = listener.local_addr().expect("an address");
    let (heard, hears) = channel();
    // It ends with the program of the test.
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let stream = StreamOwned::new(ServerConnection::new(tls.clone()).expect("a connection"), stream);
            let _ended = converse(stream, &heard);
        }
    });
    (address, made.cert.der().to_vec(), hears)
}

/// Send one letter with the configuration `text`; what the names were asked for, too.
fn send(text: &str, password: Option<&str>, server: SocketAddr, root: &[u8]) -> Option<(Result<(), MailError>, usize)> {
    let configuration = Configuration::parse(text.as_bytes()).expect("a configuration");
    let secrets = SimulatedDisk::new();
    if let Some(password) = password {
        let name = FileName::new("mail-password").expect("a name");
        secrets.write(&name, password.as_bytes()).expect("written");
    }
    let asked = Arc::new(Mutex::new(Vec::new()));
    let network = Here {
        server,
        asked: asked.clone(),
    };
    let list = List::new(&configuration, OtherHosts::default());
    let clock = Arc::new(SystemMonotonic::new());
    let outbound = Outbound::over(
        &configuration,
        list,
        system_tls().expect("roots"),
        Box::new(network),
        clock,
    );
    let tls = tls_of_roots(&[root.to_vec()]).expect("roots");
    let addresses = Arc::new(|_: &Person| Some("ana@example.com".to_owned()));
    let way = |server: &_| Arc::new(MailWay::new(Arc::new(outbound), server, tls)) as _;
    let mail = mail_of(&configuration, &secrets, way, addresses, Arc::new(SystemClock))?;
    let person = Person {
        issuer: "https://id.example.com".to_owned(),
        subject: "ana".to_owned(),
    };
    let letter = Letter {
        subject: "Ornis".to_owned(),
        text: "A text.".to_owned(),
    };
    let sent = mail.send(&person, &letter);
    let asked = asked.lock().expect("no panic").len();
    Some((sent, asked))
}

const CONFIGURED: &str = "[mail]\nserver = \"mail.example.com\"\nsender = \"ornis@example.com\"\n";

#[test]
fn acs_6_2_cfg_3_1_a_letter_arrives_over_real_tls() {
    let (address, root, hears) = server(NAME);
    let text = format!("{CONFIGURED}user = \"ornis\"\n");
    assert_eq!(send(&text, Some("the-password"), address, &root), Some((Ok(()), 1)));
    let heard: Vec<String> = hears.try_iter().collect();
    for line in ["AUTH PLAIN", "RCPT TO:<ana@example.com>", "QSB0ZXh0Lg=="] {
        assert!(heard.iter().any(|said| said.starts_with(line)), "{line}: {heard:?}");
    }
}

/// The name of the server is always proved, and nothing is said to another.
#[test]
fn cfg_2_a_server_that_is_another_one_receives_nothing() {
    let (address, root, hears) = server("other.example.com");
    assert_eq!(send(CONFIGURED, None, address, &root), Some((Err(MailError), 1)));
    let (_, unknown, _) = server(NAME);
    let (address, _, hears_too) = server(NAME);
    assert_eq!(send(CONFIGURED, None, address, &unknown), Some((Err(MailError), 1)));
    assert_eq!(hears.try_iter().chain(hears_too.try_iter()).count(), 0);
}

/// Without a server, an address that sends, or the password of its user, there is no mail and no connection.
#[test]
fn cfg_2_what_is_not_configured_sends_nothing() {
    let (address, root, _) = server(NAME);
    for text in [
        "",
        "[mail]\nserver = \"mail.example.com\"\n",
        "[mail]\nsender = \"ornis@example.com\"\n",
        &format!("{CONFIGURED}user = \"ornis\"\n"),
    ] {
        assert_eq!(send(text, None, address, &root), None, "{text}");
    }
}
