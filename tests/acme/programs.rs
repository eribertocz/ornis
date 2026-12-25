//! Pebble and BIND 9 for the tests against real programs (NET-3.7, NET-3.9, decision 77): both listen only on the
//! loopback address of a computer of the test (`tests/network/computers.rs`), and end with it. The programs are those that
//! `fetch.py` put in the folder of [`FOLDER`]: without them the test fails, and is never skipped.
//! Shared by the tests of several crates with `#[path]`.
#![allow(
    clippy::expect_used,
    clippy::panic,
    dead_code,
    reason = "a test module: a failed expectation is a failed test, and each test file uses a part"
)]

use ornis_acme::{Answer, Exchanging, NoAnswer, Request, Transport};
use ornis_configuration::{Configuration, HttpsAddress};
use ornis_outbound::{
    Destination, Endpoint, Exchange, Limits, List, OtherHosts, Outbound, Request as OutboundRequest, tls_of_roots,
};
use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, Issuer, KeyPair, KeyUsagePurpose};
use std::fs::File;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

/// The variable that names the folder of the programs.
const FOLDER: &str = "ORNIS_ACME_PROGRAMS";
/// The name of the key of the DNS permission.
const KEY_NAME: &str = "ornis-key";
/// The address of the DNS server.
pub const DNS: &str = "127.0.0.1:53";
/// The directory of Pebble, and the page of its root.
const DIRECTORY: &str = "https://127.0.0.1:14000/dir";
const ROOT: &str = "https://127.0.0.1:15000/roots/0";

fn programs() -> PathBuf {
    let folder = std::env::var_os(FOLDER).unwrap_or_else(|| panic!("{FOLDER} names no folder: run `just acme`"));
    PathBuf::from(folder)
}

/// A program that ends with the test.
pub struct Running {
    child: Child,
    said: PathBuf,
}

impl Running {
    fn start(command: &mut Command, said: PathBuf, address: &str) -> Self {
        let output = File::create(&said).expect("a file");
        let errors = output.try_clone().expect("a file");
        let child = command.stdin(Stdio::null()).stdout(output).stderr(errors).spawn();
        let mut running = Self {
            child: child.expect("the program starts"),
            said,
        };
        for _ in 0..200 {
            if TcpStream::connect(address).is_ok() {
                return running;
            }
            let ended = running.child.try_wait().expect("a child");
            assert!(ended.is_none(), "it ended: {}", running.said());
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("it does not listen on {address}: {}", running.said());
    }

    /// What it wrote.
    pub fn said(&self) -> String {
        String::from_utf8_lossy(&std::fs::read(&self.said).unwrap_or_default()).into_owned()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _killed = self.child.kill();
        let _ended = self.child.wait();
    }
}

/// A folder of its own for the test `name`, empty.
pub fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("ornis-acme-{name}-{}", std::process::id()));
    let _earlier = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder");
    folder
}

/// The zone `name`, with the lines `records`.
fn zone(name: &str, records: &str) -> String {
    format!(
        "$TTL 1\n@ IN SOA ns.{name}. root.{name}. 1 3600 600 86400 1\n@ IN NS ns.{name}.\nns IN A 127.0.0.1\n{records}"
    )
}

/// BIND 9 with three zones. In `example.com` and `acme.example.net` the key `key`, in base64, may write TXT records;
/// in `example.org` it may write nothing, and the challenges of the names of `ornis.example.org` are delegated to the
/// second one with the lines `delegations`.
pub fn bind(folder: &Path, key: &str, delegations: &str) -> Running {
    let other = "_acme-challenge.data.ornis IN TXT \"of another program\"\n";
    let zones = [
        ("example.com", other, true),
        ("acme.example.net", "", true),
        ("example.org", delegations, false),
    ];
    let place = folder.display();
    let mut settings = format!(
        "options {{ directory \"{place}\"; listen-on port 53 {{ 127.0.0.1; }}; listen-on-v6 {{ none; }}; recursion yes; \
         allow-recursion {{ 127.0.0.1; }}; dnssec-validation no; pid-file none; lock-file none; allow-transfer {{ none; }}; \
         notify no; session-keyfile \"{place}/session.key\"; }};\ncontrols {{ }};\n\
         key \"{KEY_NAME}\" {{ algorithm hmac-sha256; secret \"{key}\"; }};\n"
    );
    for (name, records, may_write) in zones {
        std::fs::write(folder.join(name), zone(name, records)).expect("written");
        let policy = if may_write {
            format!("grant {KEY_NAME} zonesub TXT;")
        } else {
            String::new()
        };
        let policy = if policy.is_empty() {
            policy
        } else {
            format!("update-policy {{ {policy} }};")
        };
        settings += &format!("zone \"{name}\" {{ type primary; file \"{name}\"; {policy} }};\n");
    }
    let file = folder.join("named.conf");
    std::fs::write(&file, settings).expect("written");
    let programs = programs();
    let mut command = Command::new(programs.join("usr/sbin/named"));
    command
        .args(["-g", "-n", "1", "-c"])
        .arg(&file)
        .env("LD_LIBRARY_PATH", programs.join("usr/lib/x86_64-linux-gnu"));
    Running::start(&mut command, folder.join("named.log"), DNS)
}

/// Pebble, and the way to it.
pub struct Pebble {
    pub running: Running,
    tls_root: Vec<u8>,
}

/// The certificate with which Pebble proves its address: its files, and the root that signed it.
fn certificate_of_pebble(folder: &Path) -> Vec<u8> {
    let mut root = CertificateParams::new(Vec::new()).expect("parameters");
    root.distinguished_name.push(DnType::CommonName, "The root of a test");
    root.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    root.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    let root_key = KeyPair::generate().expect("a key");
    let made = root.self_signed(&root_key).expect("signed").der().to_vec();
    let (leaf, key) = (
        CertificateParams::new(vec!["127.0.0.1".to_owned()]).expect("an address"),
        KeyPair::generate().expect("a key"),
    );
    let leaf = leaf.signed_by(&key, &Issuer::new(root, root_key)).expect("signed");
    std::fs::write(folder.join("pebble.pem"), leaf.pem()).expect("written");
    std::fs::write(folder.join("pebble.key"), key.serialize_pem()).expect("written");
    made
}

/// Start Pebble, which asks `dns` for the records; without one it takes every name as proved.
pub fn pebble(folder: &Path, dns: Option<&str>) -> Pebble {
    let tls_root = certificate_of_pebble(folder);
    let place = folder.display();
    let settings = format!(
        r#"{{"pebble": {{"listenAddress": "127.0.0.1:14000", "managementListenAddress": "127.0.0.1:15000",
        "certificate": "{place}/pebble.pem", "privateKey": "{place}/pebble.key", "httpPort": 5002, "tlsPort": 5001,
        "ocspResponderURL": "", "externalAccountBindingRequired": false}}}}"#
    );
    let file = folder.join("pebble.json");
    std::fs::write(&file, settings).expect("written");
    let mut command = Command::new(programs().join("pebble"));
    command.arg("-config").arg(&file);
    // Its own faults are drawn at random: those of an authority are in the tests of the crates, at every step.
    command
        .env("PEBBLE_VA_NOSLEEP", "1")
        .env("PEBBLE_WFE_NONCEREJECT", "0")
        .env("PEBBLE_AUTHZREUSE", "0");
    match dns {
        Some(dns) => command.args(["-dnsserver", dns]),
        None => command.env("PEBBLE_VA_ALWAYS_VALID", "1"),
    };
    let running = Running::start(&mut command, folder.join("pebble.log"), "127.0.0.1:15000");
    Pebble { running, tls_root }
}

/// The directory of Pebble.
pub fn directory() -> HttpsAddress {
    HttpsAddress::parse(DIRECTORY).expect("an address")
}

/// The way to Pebble, through the one door of the outbound connections. Its terms are at a `data:` address, which no
/// public authority has and `ornis` refuses: they are changed here for those of a page.
pub struct Way(Box<dyn Fn(HttpsAddress, Request) -> Exchanging + Send + Sync>);

impl Pebble {
    /// The way of a client.
    pub fn way(&self) -> Way {
        let configuration = Configuration::parse(b"").expect("a configuration");
        let hosts = [DIRECTORY, ROOT].map(|address| Endpoint::of(&HttpsAddress::parse(address).expect("an address")));
        let other = OtherHosts {
            acme_authority: hosts.to_vec(),
            ..OtherHosts::default()
        };
        let tls = tls_of_roots(std::slice::from_ref(&self.tls_root)).expect("a root");
        let door = Outbound::new(&configuration, List::new(&configuration, other), tls.clone());
        let door = Arc::new(door);
        Way(Box::new(move |authority, request| {
            let (door, tls) = (door.clone(), tls.clone());
            Box::pin(async move {
                let to = OutboundRequest {
                    destination: Destination::AcmeAuthority,
                    endpoint: Endpoint::of(&authority),
                    action: None,
                };
                let sent = ornis_outbound::http::Request {
                    method: request.method,
                    target: request.target,
                    headers: request.headers,
                    body: request.body,
                };
                let asked = Exchange {
                    to: &to,
                    condition: None,
                    server: None,
                    tls: &tls,
                    limits: Limits {
                        time: Duration::from_secs(15),
                        body: 256 * 1024,
                    },
                };
                let answer = door.exchange(asked, &sent).await.map_err(|_| NoAnswer)?;
                Ok(Answer {
                    status: answer.status,
                    headers: answer.headers,
                    body: with_a_page(answer.body),
                })
            })
        }))
    }

    /// The root of its certificates, in PEM.
    pub fn root(&self) -> String {
        let page = HttpsAddress::parse(ROOT).expect("an address");
        let request = Request {
            method: "GET".to_owned(),
            target: page.path.clone(),
            ..Request::default()
        };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
        let answer = runtime
            .expect("a runtime")
            .block_on(self.way().exchange(&page, request));
        String::from_utf8(answer.expect("the root").body).expect("PEM")
    }
}

impl Transport for Way {
    fn exchange(&self, authority: &HttpsAddress, request: Request) -> Exchanging {
        (self.0)(authority.clone(), request)
    }
}

/// `body`, with the page of the terms of the tests when it is a directory whose terms are at a `data:` address.
fn with_a_page(body: Vec<u8>) -> Vec<u8> {
    let Ok(mut document) = serde_json::from_slice::<serde_json::Value>(&body) else {
        return body;
    };
    let Some(terms) = document.pointer_mut("/meta/termsOfService") else {
        return body;
    };
    if terms.as_str().is_some_and(|terms| terms.starts_with("data:")) {
        *terms = serde_json::json!("https://pages.example/terms");
    }
    document.to_string().into_bytes()
}
