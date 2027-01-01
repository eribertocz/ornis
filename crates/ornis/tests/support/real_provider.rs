//! The real program of the bundled provider, started on the loopback of this computer with the settings of
//! IDP-4.7, an invented authority and a state of its own.
#![allow(
    clippy::expect_used,
    dead_code,
    reason = "test support, not used whole by every test program"
)]

use ornis::identity::ProviderOfThisComputer;
use ornis_authority::{AuthorityLifetimes, create_authority};
use ornis_clock::{Deadline, SystemClock, SystemMonotonic};
use ornis_configuration::{Configuration, Host};
use ornis_identity::exchange::{Answer, LocalProvider, Request};
use ornis_identity::{PocketId, PocketIdPreparation, Secret, Settings, Way};
use ornis_names::{InstallationName, Service, ServiceName};
use ornis_outbound::{Endpoint, List, OtherHosts, Outbound, system_tls, tls_of_roots};
use ornis_random::SystemRandomness;
use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, TcpListener, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// The longest time that the provider takes to stop.
const LONGEST_STOP: Duration = Duration::from_secs(60);

/// The program, downloaded once and never used before its SHA-256 is the pinned one.
pub fn program() -> PathBuf {
    let script = "const { program } = await import(process.argv[1]); process.stdout.write(await program());";
    let module = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/identity/lib/program.mjs");
    let module = module.canonicalize().expect("the tests of the identity");
    let output = Command::new("node")
        .args(["--input-type=module", "-e", script])
        .arg(address_of_file(&module))
        .output()
        .expect("node, which the tests of the identity need");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    PathBuf::from(String::from_utf8(output.stdout).expect("a path"))
}

/// `path` as a `file:` address, as an import of Node asks on Windows.
fn address_of_file(path: &Path) -> String {
    let text = path.display().to_string();
    let text = text.trim_start_matches(r"\\?\").replace('\\', "/");
    format!("file:///{}", text.trim_start_matches('/'))
}

/// A port that nobody uses over TCP nor UDP now.
fn free_port() -> u16 {
    loop {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|listener| listener.local_addr())
            .expect("a port")
            .port();
        if UdpSocket::bind((Ipv4Addr::LOCALHOST, port)).is_ok() {
            return port;
        }
    }
}

/// The provider of one test. Its process ends with it, and its folder goes.
pub struct RealProvider {
    program: PathBuf,
    pub folder: PathBuf,
    name: ServiceName,
    root: Vec<u8>,
    port: u16,
    child: Option<Child>,
    pub preparation_key: Secret,
}

impl RealProvider {
    /// A provider with nobody, not started.
    pub fn new(test: &str) -> Self {
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
        let _absent = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.join("state")).expect("a folder");
        let installation = InstallationName::parse("office").expect("a name");
        let authority = create_authority(&installation, AuthorityLifetimes::INSTALLATION, &SystemClock);
        let authority = authority.expect("an authority");
        let name = ServiceName::new(&installation, Service::BundledProvider);
        let leaf = authority
            .intermediate
            .issue_leaf(&name.host(), &SystemClock)
            .expect("a leaf");
        let keep = |file: &str, text: &str| std::fs::write(folder.join(file), text).expect("written");
        keep("root.pem", authority.root.pem());
        keep("leaf.pem", leaf.chain_pem());
        keep("leaf-key.pem", leaf.key().expose_pem());
        let secret = || Secret::draw(&SystemRandomness).expect("randomness");
        let preparation_key = secret();
        keep("encryption-key", secret().expose());
        keep("preparation-key", preparation_key.expose());
        for image in ornis_identity::IMAGES {
            std::fs::write(folder.join(image.file), image.content).expect("written");
        }
        Self {
            program: program(),
            name,
            root: authority.root.der().to_vec(),
            port: free_port(),
            child: None,
            preparation_key,
            folder,
        }
    }

    pub fn issuer(&self) -> String {
        format!("https://{}:{}", self.name.host(), self.port)
    }

    fn command(&self, in_preparation: bool) -> Command {
        let file = |name: &str| self.folder.join(name);
        let (state, issuer) = (file("state"), self.issuer());
        let (encryption, leaf, key) = (file("encryption-key"), file("leaf.pem"), file("leaf-key.pem"));
        let (root, preparation) = (file("root.pem"), file("preparation-key"));
        let settings = Settings {
            address: &issuer,
            listens_on: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: self.port,
            own_port: free_port(),
            notified: BTreeSet::from(["office.example".to_owned()]),
            state: &state,
            encryption_key: &encryption,
            certificate: &leaf,
            certificate_key: &key,
            roots: Some(&root),
            preparation_key: in_preparation.then_some(preparation.as_path()),
            images: Some(&self.folder),
        };
        let mut command = Command::new(&self.program);
        command
            .current_dir(&self.folder)
            .env_clear()
            .envs(settings.environment());
        for system in ["PATH", "SystemRoot", "TEMP", "TMP", "TMPDIR"] {
            if let Some(value) = std::env::var_os(system) {
                command.env(system, value);
            }
        }
        command
    }

    /// Start it, and wait until it answers. After an end by force it refuses to start for 90 seconds.
    pub fn start(&mut self, in_preparation: bool) {
        let limit = Deadline::after(Duration::from_secs(150));
        loop {
            assert!(limit.remaining().is_some(), "the provider did not start in time");
            let log = std::fs::File::create(self.folder.join("log")).expect("a log");
            let mut child = self
                .command(in_preparation)
                .stdin(Stdio::null())
                .stdout(log.try_clone().expect("the log"))
                .stderr(log)
                .spawn()
                .expect("the program starts");
            let health = Request {
                method: "GET".to_owned(),
                target: "/healthz".to_owned(),
                ..Request::default()
            };
            let way = self.way();
            while child.try_wait().expect("a process").is_none() {
                if way.exchange(&health).is_ok_and(|answer| answer.status == 204) {
                    self.child = Some(child);
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let log = std::fs::read_to_string(self.folder.join("log")).unwrap_or_default();
            assert!(log.contains("already one instance"), "it did not start: {log}");
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// Stop it as a service manager does; on Windows a test has only its end by force.
    pub fn stop(&mut self) {
        let Some(mut child) = self.child.take() else { return };
        #[cfg(unix)]
        {
            let identifier = child.id().to_string();
            let _asked = Command::new("kill").args(["-TERM", &identifier]).status();
        }
        #[cfg(not(unix))]
        {
            let _ended = child.kill();
        }
        let limit = Deadline::after(LONGEST_STOP);
        while child.try_wait().expect("a process").is_none() {
            let is_in_time = limit.remaining().is_some();
            if !is_in_time {
                let _ended = child.kill();
            }
            assert!(is_in_time, "the provider did not stop when it was asked");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Run one of its commands, with its settings and its state.
    pub fn run(&self, arguments: &[&str]) -> std::process::Output {
        let mut command = self.command(false);
        command.args(arguments).output().expect("the command runs")
    }

    /// The same once it is stopped. After an end by force, the only one of a test on Windows, it counts as running for 90 seconds,
    /// as for a start.
    pub fn run_stopped(&self, arguments: &[&str]) -> std::process::Output {
        let limit = Deadline::after(Duration::from_secs(150));
        loop {
            let output = self.run(arguments);
            let is_held = String::from_utf8_lossy(&output.stderr).contains("must be stopped first");
            if !is_held || limit.remaining().is_none() {
                return output;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }

    /// The way to it, through the real door of the outbound connections.
    pub fn way(&self) -> ProviderOfThisComputer {
        let configuration = Configuration::parse(b"").expect("the defaults");
        let at = Endpoint {
            host: Host::Address(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            port: self.port,
        };
        let server = Endpoint {
            host: Host::parse(&self.name.host()).expect("a name"),
            port: self.port,
        };
        let other = OtherHosts {
            identity_provider: vec![at.clone()],
            ..OtherHosts::default()
        };
        let list = List::new(&configuration, other);
        let outbound = Outbound::new(&configuration, list, system_tls().expect("the roots of the system"));
        let tls = tls_of_roots(std::slice::from_ref(&self.root)).expect("the root");
        ProviderOfThisComputer::new(Arc::new(outbound), at, server, tls).expect("a runtime")
    }

    /// Send one request as anybody does.
    pub fn send(&self, method: &str, target: &str, body: Option<&serde_json::Value>) -> Answer {
        let mut request = Request {
            method: method.to_owned(),
            target: target.to_owned(),
            ..Request::default()
        };
        if let Some(body) = body {
            request = request.header("content-type", "application/json");
            request.body = body.to_string().into_bytes();
        }
        self.way().exchange(&request).expect("an answer")
    }

    pub fn preparation(&self) -> PocketIdPreparation {
        PocketIdPreparation::new(
            Way::new(Arc::new(self.way()), self.issuer()),
            self.preparation_key.clone(),
        )
    }

    /// The provider as `ornis` reaches it with the client secret `secret`.
    pub fn door(&self, secret: Secret) -> PocketId {
        let way = Way::new(Arc::new(self.way()), self.issuer());
        PocketId::new(way, secret, Arc::new(SystemMonotonic::new()))
    }

    /// Everything that it wrote on its log since its last start.
    pub fn log(&self) -> String {
        std::fs::read_to_string(self.folder.join("log")).expect("its log")
    }
}

impl Drop for RealProvider {
    fn drop(&mut self) {
        if let Some(child) = &mut self.child {
            let _ended = child.kill();
            let _waited = child.wait();
        }
        let _gone = std::fs::remove_dir_all(&self.folder);
    }
}
