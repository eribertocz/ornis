//! The console of `ornis run`: when it listens, with which certificate, and what a new start forgets (ADM-1.10).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis::arguments::Folders;
use ornis::office::Office;
use ornis::service_watch::Services;
use ornis_local_call::{CallError, Caller, Pieces};
use ornis_module::{Layout, Owner};
use ornis_services::SimulatedServices;
use rustls::{ClientConfig, RootCertStore};
use rustls_pki_types::{CertificateDer, ServerName};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{Program, folders};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;

const CONFIGURATION: &str = "installation.name = 'office'\n[identity]\npath = 'company'\nissuer = 'https://login.example.com'\nconsole_client = 'console'\n[roles]\nadministrator.group = 'admins'\n";
const HOST: &str = "office-admin.local";

/// An updater that is not there.
struct Nobody;

impl Caller for Nobody {
    fn call(&self, _: &[u8]) -> Result<Vec<u8>, CallError> {
        Err(CallError::Closed)
    }

    fn call_with(&self, _: &[u8], _: &mut dyn Pieces) -> Result<Vec<u8>, CallError> {
        Err(CallError::Closed)
    }
}

/// A computer whose console listens at a free port of it.
struct Computer {
    program: Program,
    folders: Folders,
    secrets: PathBuf,
    asked: Arc<Mutex<Option<SocketAddr>>>,
    there: Arc<Mutex<Option<SocketAddr>>>,
}

impl Computer {
    fn new(test: &str) -> Self {
        let folders = folders(test, Some(CONFIGURATION));
        let layout = Layout::linux(&folders.state.with_file_name("computer"));
        let secrets = layout.secrets(Owner::Ornis);
        std::fs::create_dir_all(&secrets).expect("a folder");
        let mut program = Program::new();
        program.office = Some(Office {
            services: Services {
                layout,
                manager: Arc::new(SimulatedServices::default()),
            },
            updater: Arc::new(Nobody),
        });
        let (asked, there) = (Arc::new(Mutex::default()), Arc::new(Mutex::default()));
        let (is_asked, is_there) = (asked.clone(), there.clone());
        program.listen = Arc::new(move |address| {
            *is_asked.lock().expect("no panic") = Some(address);
            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            *is_there.lock().expect("no panic") = Some(listener.local_addr()?);
            Ok(listener)
        });
        Self {
            program,
            folders,
            secrets,
            asked,
            there,
        }
    }

    /// Give the console a new certificate.
    fn certify(&self) -> CertificateDer<'static> {
        let made = rcgen::generate_simple_self_signed([HOST.to_owned()]).expect("a certificate");
        let write = |name: &str, text: String| std::fs::write(self.secrets.join(name), text).expect("written");
        write("console.tls.key", made.signing_key.serialize_pem());
        write("console.tls.certificate", made.cert.pem());
        made.cert.der().clone()
    }

    /// What the console answers to `GET path`, once it is there with the certificate `trusted`.
    async fn says(&self, trusted: &CertificateDer<'static>, path: &str) -> String {
        let mut connection = self.connect(trusted).await;
        let request = format!("GET {path} HTTP/1.1\r\nhost: {HOST}:7443\r\nconnection: close\r\n\r\n");
        connection.write_all(request.as_bytes()).await.expect("sent");
        let mut answer = String::new();
        let _end = connection.read_to_string(&mut answer).await;
        answer
    }

    /// A connection to the console, once it is there with the certificate `trusted`.
    async fn connect(&self, trusted: &CertificateDer<'static>) -> TlsStream<TcpStream> {
        let mut roots = RootCertStore::empty();
        roots.add(trusted.clone()).expect("a root");
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let client = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
        let client = client
            .expect("versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(client));
        for _ in 0..200 {
            tokio::time::sleep(Duration::from_millis(50)).await;
            let Some(address) = *self.there.lock().expect("no panic") else {
                continue;
            };
            let Ok(connection) = TcpStream::connect(address).await else {
                continue;
            };
            let name = ServerName::try_from(HOST).expect("a name");
            if let Ok(connection) = connector.connect(name, connection).await {
                return connection;
            }
        }
        unreachable!("the console never came")
    }
}

#[test]
fn arc_3_1_the_console_listens_once_it_has_its_certificate_and_takes_a_new_one() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    runtime.expect("a runtime").block_on(listens());
}

async fn listens() {
    let computer = Computer::new("console-run");
    let (keep, kept) = tokio::sync::oneshot::channel();
    let does = async {
        // Without a certificate it does not listen at all.
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert_eq!(*computer.asked.lock().expect("no panic"), None);
        let first = computer.certify();
        let answer = computer.says(&first, "/api/1/session").await;
        assert!(
            answer.starts_with("HTTP/1.1 401") && answer.contains(r#""session":"absent""#),
            "{answer}"
        );
        // At the address of an installation of one computer, and at no other.
        let asked = computer.asked.lock().expect("no panic").expect("an address");
        assert_eq!((asked.port(), asked.ip().is_loopback()), (7443, true));
        let second = computer.certify();
        assert!(
            computer
                .says(&second, "/api/1/session")
                .await
                .starts_with("HTTP/1.1 401")
        );
        // The provider of the company cannot be reached: a page, and nothing of it in the log.
        let failed = computer.says(&second, "/sign-in").await;
        assert!(
            failed.starts_with("HTTP/1.1 500") && failed.contains("Ornis could not complete the sign-in."),
            "{failed}"
        );
        // Somebody is still there when the program stops.
        let _kept = keep.send(computer.connect(&second).await);
    };
    let (code, _) = computer.program.run(&computer.folders, "en", does).await;
    assert_eq!(code, 0);
    let mut open = kept.await.expect("a connection");
    let ended = tokio::time::timeout(Duration::from_secs(5), open.read(&mut [0; 16])).await;
    assert!(!matches!(ended.expect("nobody waits for it"), Ok(1..)));
    let there = computer.there.lock().expect("no panic").expect("it listened");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(TcpStream::connect(there).await.is_err(), "it ends with the program");
    assert!(
        computer
            .program
            .messages()
            .iter()
            .all(|line| !line.contains("login.example.com"))
    );
}
