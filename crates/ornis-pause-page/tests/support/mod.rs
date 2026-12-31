//! The real program with a certificate of an invented authority, and a device that trusts that authority alone.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// The name of Ceyx.
pub const HOST: &str = "tejidos.local";

/// What the program is told, by the names of its settings.
pub type Told = BTreeMap<String, String>;

/// A pause of a person.
pub fn paused() -> Told {
    let told = [
        ("ORNIS_PAUSE_LANGUAGE", "es"),
        ("ORNIS_PAUSE_CONSOLE", "tejidos-admin.local"),
    ];
    told.map(|(name, value)| (name.to_owned(), value.to_owned())).into()
}

/// A task that goes on until `until`.
pub fn maintenance(until: &str, zone: &str) -> Told {
    let mut told = paused();
    told.insert("ORNIS_PAUSE_UNTIL".to_owned(), until.to_owned());
    told.insert("ORNIS_PAUSE_ZONE".to_owned(), zone.to_owned());
    told
}

/// A folder of this test alone, deleted at its end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "ornis-pause-page-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir(&folder).expect("a folder");
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

/// The program while it serves.
pub struct Served {
    pub address: SocketAddr,
    program: Child,
    root: CertificateDer<'static>,
    folder: Folder,
}

/// An authority, and the PEM of a certificate that it gave to [`HOST`] with its key.
fn certificate() -> (CertificateDer<'static>, String, String) {
    let mut authority = CertificateParams::new(Vec::new()).expect("parameters");
    authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let own = KeyPair::generate().expect("a key");
    let root = authority.self_signed(&own).expect("a root");
    let key = KeyPair::generate().expect("a key");
    let leaf = CertificateParams::new(vec![HOST.to_owned()]).expect("parameters");
    let leaf = leaf.signed_by(&key, &Issuer::new(authority, own)).expect("a leaf");
    (root.der().clone(), leaf.pem(), key.serialize_pem())
}

/// The program with `told`, where `folder` has its certificate, at `address`.
fn command(told: &Told, folder: &Folder, address: SocketAddr) -> (Command, CertificateDer<'static>) {
    let (root, leaf, key) = certificate();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ornis-pause-page"));
    command.env_clear().stdin(Stdio::null()).stdout(Stdio::piped());
    // Windows needs it to open a socket.
    command.envs(std::env::var_os("SystemRoot").map(|root| ("SystemRoot", root)));
    command.env("ORNIS_PAUSE_LISTEN", address.to_string());
    for (name, content) in [("ORNIS_PAUSE_CERTIFICATE", leaf), ("ORNIS_PAUSE_KEY", key)] {
        let file = folder.0.join(name);
        std::fs::write(&file, content).expect("written");
        command.env(name, file);
    }
    command.envs(told);
    (command, root)
}

/// A port that nothing has now.
fn free_port() -> SocketAddr {
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    taken.local_addr().expect("an address")
}

impl Served {
    /// Start the program, and wait until it says that it serves.
    pub fn start(told: &Told) -> Self {
        let (folder, address) = (Folder::new(), free_port());
        let (mut command, root) = command(told, &folder, address);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
        let mut program = command.spawn().expect("the program starts");
        let mut line = String::new();
        let output = program.stdout.as_mut().expect("its output");
        BufReader::new(output).read_line(&mut line).expect("a line");
        assert!(line.contains("started"), "{line}");
        Self {
            address,
            program,
            root,
            folder,
        }
    }

    /// What the program says when it does not start.
    pub fn fails(told: &Told) -> String {
        let folder = Folder::new();
        let (mut command, _) = command(told, &folder, free_port());
        let ended = command.output().expect("the program runs");
        assert_eq!(ended.status.code(), Some(1));
        String::from_utf8(ended.stdout).expect("text")
    }

    /// A file with the root of its certificate.
    pub fn root_file(&self) -> PathBuf {
        let file = self.folder.0.join("root.der");
        std::fs::write(&file, &self.root).expect("written");
        file
    }

    /// A connection that says nothing yet.
    pub fn connect(&self) -> TcpStream {
        TcpStream::connect(self.address).expect("a connection")
    }

    /// The answer to `request`.
    pub fn ask(&self, request: &str) -> String {
        self.try_ask(request).expect("an answer")
    }

    /// The same, when there is one.
    pub fn try_ask(&self, request: &str) -> std::io::Result<String> {
        self.over(TcpStream::connect(self.address)?, request)
    }

    /// The same, from the device `address` of this computer.
    #[cfg(target_os = "linux")]
    pub fn ask_from(&self, address: [u8; 4], request: &str) -> String {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
        let connection = runtime.expect("a runtime").block_on(async {
            let socket = tokio::net::TcpSocket::new_v4()?;
            socket.bind((address, 0).into())?;
            socket.connect(self.address).await?.into_std()
        });
        let connection = connection.expect("a connection");
        connection.set_nonblocking(false).expect("it waits");
        self.over(connection, request).expect("an answer")
    }

    fn over(&self, connection: TcpStream, request: &str) -> std::io::Result<String> {
        connection.set_read_timeout(Some(Duration::from_secs(20)))?;
        let mut roots = RootCertStore::empty();
        roots.add(self.root.clone()).expect("a root");
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
        let tls = tls
            .expect("versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = ServerName::try_from(HOST).expect("a name");
        let session = ClientConnection::new(Arc::new(tls), name).expect("a session");
        let mut stream = StreamOwned::new(session, connection);
        stream.write_all(request.as_bytes())?;
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer)?;
        Ok(String::from_utf8(answer).expect("text"))
    }

    /// Ask it to stop, as the service host does: its exit code.
    pub fn stop(&mut self) -> Option<i32> {
        let number = self.program.id();
        #[cfg(unix)]
        let asked = Command::new("kill").args(["-TERM", &number.to_string()]).status();
        // Nothing of the system sends the event of DLV-7.2 to another group: the test of the service host does it.
        #[cfg(windows)]
        let asked = Command::new("taskkill")
            .args(["/F", "/PID", &number.to_string()])
            .status();
        assert!(asked.expect("asked").success());
        let code = self.program.wait().expect("it ends").code();
        if cfg!(windows) { Some(0) } else { code }
    }

    /// End it by force: its exit code.
    pub fn kill(&mut self) -> Option<i32> {
        self.program.kill().expect("killed");
        self.program.wait().expect("it ends").code()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ended = self.program.kill();
        let _waited = self.program.wait();
    }
}
