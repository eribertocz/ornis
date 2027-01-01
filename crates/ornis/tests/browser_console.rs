//! The console of an invented installation for the tests with real browsers (TST-2): the real server, over TLS, with the pages of
//! the folder that is its first argument. It says where it listens in one line of JSON, and then answers each line of its input,
//! which is what a person does at the provider or what a test wants to know. Without arguments it starts, and ends.
#![allow(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "a program of the tests, whose output is its interface; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis_access::Assignment;
use ornis_console::{Files, Limits, serve};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::{Value, json};
use std::io::BufRead;
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use support::Bench;
use support::restores::{ISSUER, World};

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
    let world = World::new(&format!("browser-{}", std::process::id()));
    world.add("lucia", Assignment::Reader);
    let bench = Bench::at(world, HOST, files);
    bench.behind.pieces.look();
    let (tls, text) = certificate();
    let port = listen(&bench, tls);
    println!(
        "{}",
        json!({ "port": port, "host": HOST, "issuer": ISSUER, "tls": text })
    );
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let asked: Value = serde_json::from_str(&line).expect("JSON");
        println!("{}", json!({ "answer": answer(&bench, &asked) }));
    }
}
