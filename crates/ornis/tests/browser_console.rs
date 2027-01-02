//! The console of an invented installation for the tests with real browsers (TST-2): the real server, over TLS, with the pages of
//! the folder that is its first argument. It says where it listens in one line of JSON, and then answers each line of its input,
//! which is what a person does at the provider or what a test wants to know. Its second argument says which installation it is.
//! Without arguments it starts, and ends.
#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "a program of the tests, whose output is its interface; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::disks::Where;
use ornis::network::guide::Guide;
use ornis::network::root_file::{RootServer, ServedRoot};
use ornis_access::Assignment;
use ornis_catalog::Catalogs;
use ornis_console::{Files, Limits, serve};
use ornis_durable::{Disk, FileName, Room, SimulatedDisk, SimulatedRoom};
use ornis_identity::{IdentityProvider, Secret};
use ornis_names::{Interface, InterfaceKind};
use ornis_notices::Cause;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{Value, json};
use std::io::BufRead;
use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use support::Bench;
use support::restores::{ISSUER, World, subject};

const HOST: &str = "admin.acme.example";

/// A certificate for every name of the tests: the TLS of the server, and both as text for the servers of the tests.
fn certificate() -> (Arc<rustls::ServerConfig>, Value) {
    let issuer = ISSUER
        .trim_start_matches("https://")
        .split(':')
        .next()
        .unwrap_or_default();
    let names = ["acme.example", "*.acme.example", issuer].map(str::to_owned);
    let made = rcgen::generate_simple_self_signed(names).expect("a certificate");
    let text = json!({ "certificate": made.cert.pem(), "key": made.signing_key.serialize_pem() });
    let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(made.signing_key.serialize_der()));
    let chain = vec![CertificateDer::from(made.cert)];
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let tls = rustls::ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions();
    let tls = tls
        .expect("versions")
        .with_no_client_auth()
        .with_single_cert(chain, key);
    (Arc::new(tls.expect("a certificate")), text)
}

/// Serve the console of `bench` in a thread: its port.
fn listen(bench: &Bench, tls: Arc<rustls::ServerConfig>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    listener.set_nonblocking(true).expect("not blocking");
    let console = bench.console.clone();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("a listener");
            let (_kept, tls) = tokio::sync::watch::channel(tls);
            serve(console, listener, tls, Limits::CONSOLE).await;
        });
    });
    port
}

/// Serve port 80, with the guide that the pages of `files` draw and an invented root, which no device of a test installs.
fn serve_the_guide(files: &Files) -> RootServer {
    let guide = Guide::new(&Catalogs::read().expect("the catalogs"), &files.stylesheet());
    let served = ServedRoot::default().guided_by(Arc::new(guide));
    served.set(b"an invented root");
    RootServer::start((Ipv4Addr::LOCALHOST, 0).into(), served).expect("served")
}

/// Let a backup be at `step`, as its journal says it; without one, no task runs.
fn put_task(bench: &Bench, step: Option<&str>) {
    let steps = [
        "remember", "pause", "copy", "resume", "verify", "write", "clear", "keep",
    ];
    let Some(step) = step else {
        return bench.forget("task.json");
    };
    let journal = json!({
        "version": 1, "task": "7c1f4a90b2d84e6f9a035d1c8e72b640", "assistant": "backup", "steps": steps, "parameters": {},
        "actor": "ornis", "action": "backup", "target": {}, "expected_end": "2026-12-26T08:00:00.000Z", "interrupted": false,
        "progress": { "phase": "applying", "step": step },
    });
    bench.write("task.json", journal.to_string().as_bytes());
}

/// A folder of another disk, of the system where the test runs.
const OTHER: &str = if cfg!(windows) { r"E:\copies" } else { "/mnt/other" };

/// The world whose console is opened: `office`, that other devices open; `bare`, without a record, so that a restore asks who goes on
/// signing in; or that of a first computer.
fn world(kind: Option<&str>) -> World {
    let world = World::new(&format!("browser-{}", std::process::id()));
    world.add("lucia", Assignment::Reader);
    match kind {
        Some("office") => {
            world.add("leo", Assignment::Administrator);
            support::configured::open_to_others(&world);
        }
        Some("bare") => {
            for file in ["record.jsonl", "record-head.json"] {
                let name = FileName::new(file).expect("a name");
                world.rotating.computer.state.remove(&name).expect("removed");
            }
        }
        _ => {}
    }
    world
}

/// Connect the other disk, where a person may keep the backups and the seals: its folder.
fn connect(bench: &Bench) -> Value {
    let room = Room {
        free: u64::MAX / 4,
        total: u64::MAX,
    };
    let volumes = &bench.world.rotating.computer.volumes;
    volumes.connect(OTHER, SimulatedDisk::new(), SimulatedRoom::new(room));
    bench.disks.connect(OTHER, Where::Disk, u64::MAX / 4);
    bench.folders.connect(OTHER, SimulatedDisk::new());
    json!(OTHER)
}

/// Join the computer of `bench` to the network of the tests, where its address is always the same.
fn join_the_network(bench: &Bench) {
    bench.interfaces.set(vec![Interface {
        name: "eth0".to_owned(),
        index: 2,
        kind: InterfaceKind::Physical,
        addresses: vec![Ipv4Addr::new(192, 168, 1, 20).into()],
        way_out: Some(100),
    }]);
}

/// Somebody uses the code of `page`, which the provider has, and who has no passkey yet makes its first one.
fn register(bench: &Bench, page: &str) {
    let provider = &bench.world.rotating.provider;
    let accounts = provider.accounts().expect("accounts");
    let code = page.rsplit('/').next().expect("a code");
    assert!(provider.use_code(&Secret::new(code.to_owned())));
    for account in accounts {
        if provider.passkeys(&account.subject).expect("passkeys").is_empty() {
            provider.add_passkey(&account.subject).expect("a passkey");
        }
    }
}

/// `person` makes another passkey at the provider.
fn add_passkey(bench: &Bench, person: &str) {
    let added = bench.world.rotating.provider.add_passkey(&subject(person));
    added.expect("a passkey");
}

/// Do what `asked` says, and what it gives.
fn answer(bench: &Bench, asked: &Value) -> Value {
    let text = |name: &str| asked[name].as_str();
    match text("do").expect("something") {
        "sign-in" => {
            let address = text("address").expect("an address");
            json!(bench.provider.sign_in(address, text("as").expect("a person")))
        }
        "task" => {
            put_task(bench, text("step"));
            Value::Null
        }
        "away" => {
            bench.provider.known().is_away = asked["is"] == true;
            Value::Null
        }
        "advance" => {
            bench
                .clock
                .advance(Duration::from_secs(asked["seconds"].as_u64().expect("seconds")));
            Value::Null
        }
        "notice" => {
            bench.found(Cause::BackupRoomLow);
            Value::Null
        }
        "sheet" => {
            let sheet = bench.world.sheet();
            json!({ "recovery": *sheet.recovery, "check_code": sheet.check_code })
        }
        "connect" => connect(bench),
        // Another device reaches port 80.
        "device" => {
            bench.behind.names.as_ref().expect("an assistant").arrive();
            Value::Null
        }
        "arrive" => {
            bench.arrive(text("link").expect("a link"), text("person").expect("a person"));
            Value::Null
        }
        "register" => {
            register(bench, text("page").expect("a page"));
            Value::Null
        }
        "passkey" => {
            add_passkey(bench, text("person").expect("a person"));
            Value::Null
        }
        // Only this module does not answer from now on.
        "down" => {
            bench.probe.fail(&[text("module").expect("a module")]);
            Value::Null
        }
        // Everything that was done, by the record.
        "record" => {
            let record = bench.running.engine.record.lock().expect("no panic");
            let entries = record.read(1, 10_000).expect("read");
            json!(entries.iter().map(|entry| json!(entry.action)).collect::<Vec<_>>())
        }
        other => unreachable!("{other}"),
    }
}

fn main() {
    let pages = std::env::args().nth(1).filter(|argument| !argument.starts_with('-'));
    let files = pages.map_or_else(Files::default, |folder| {
        Files::read(Path::new(&folder)).expect("the pages of the console")
    });
    let kind = std::env::args().nth(2);
    let mut bench = Bench::at(world(kind.as_deref()), HOST, files.clone());
    support::certify(&bench);
    join_the_network(&bench);
    bench.behind.pieces.look();
    let (tls, text) = certificate();
    let port = listen(&bench, tls.clone());
    let guide = serve_the_guide(&files);
    println!(
        "{}",
        json!({ "port": port, "guide": guide.address().port(), "host": HOST, "issuer": ISSUER, "tls": text })
    );
    let mut lines = std::io::stdin().lock().lines().map_while(Result::ok);
    while let Some(asked) = next(&mut lines) {
        if asked["do"] == "start-again" {
            // Nothing of the program before is left: who was connected to it has no answer any more.
            bench.console.put(None);
            bench = Bench::at(bench.leave(), HOST, files.clone());
            bench.behind.pieces.look();
            println!("{}", json!({ "answer": listen(&bench, tls.clone()) }));
            continue;
        }
        if asked["do"] != "restore" {
            println!("{}", json!({ "answer": answer(&bench, &asked) }));
            continue;
        }
        // The program does the restore that a person ordered, and what comes until `restored` is done meanwhile.
        bench = bench.restore_meanwhile(|bench| {
            println!("{}", json!({ "answer": null }));
            while let Some(asked) = next(&mut lines).filter(|asked| asked["do"] != "restored") {
                println!("{}", json!({ "answer": answer(bench, &asked) }));
            }
        });
        bench.behind.pieces.look();
        println!("{}", json!({ "answer": null }));
    }
}

/// What the test asks next; `None` once it ended.
fn next(lines: &mut impl Iterator<Item = String>) -> Option<Value> {
    lines.next().map(|line| serde_json::from_str(&line).expect("JSON"))
}
