//! What the program keeps of its console from its start to its end: through a restore, and at a stop (ARC-3.3, ADM-1.10).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/greeting.rs"]
mod greeting;
#[path = "support/restore_orders.rs"]
mod orders;
#[path = "support/console.rs"]
mod support;

use greeting::Known;
use ornis::console::{ConsolePart, Place, SimulatedProbe};
use ornis_console::{Files, Site};
use ornis_module::Owner;
use ornis_notices::Cause;
use rustls_pki_types::CertificateDer;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;
use support::{Bench, Browser, HOST, body};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;

const NAME: &str = "tejidos-admin.local";
const LONG: Duration = Duration::from_secs(20);

/// The part of a program, whose console listens.
struct Part {
    part: ConsolePart,
    place: Place,
    there: Known,
    trusted: CertificateDer<'static>,
}

impl Part {
    fn new(bench: &Bench) -> Self {
        let layout = bench.world.rotating.computer.installation.layout();
        let secrets = layout.secrets(Owner::Ornis);
        std::fs::create_dir_all(&secrets).expect("a folder");
        let (there, trusted) = (Known::default(), greeting::certify(&secrets, NAME));
        let listen = greeting::listen(&Known::default(), &there);
        Self {
            part: ConsolePart::new(Files::default(), listen, Arc::new(SimulatedProbe::default())),
            place: Place {
                site: Site::new(NAME, 7443),
                at: ([127, 0, 0, 1], 7443).into(),
                secrets,
            },
            there,
            trusted,
        }
    }

    /// `bench` is behind the console from now on, and its browsers ask this one.
    fn put(&self, bench: &mut Bench) {
        let monotonic = Arc::new(bench.clock.clone()) as _;
        let behind = bench.behind.clone();
        self.part
            .put(self.place.clone(), (&bench.behind.doors, &monotonic), behind, None);
        bench.console = self.part.console().expect("a console");
    }

    /// A page of `browser` that follows the task `task`.
    async fn follows(&self, browser: &Browser, task: &str) -> TlsStream<TcpStream> {
        let address = self.there.lock().expect("no panic").expect("it listens");
        let connection = greeting::connect(address, NAME, &self.trusted).await;
        let mut connection = connection.expect("it is the console");
        let cookies: Vec<String> = browser
            .cookies
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        let cookies = cookies.join("; ");
        let request = format!("GET /api/1/tasks/{task}/events HTTP/1.1\r\nhost: {HOST}\r\ncookie: {cookies}\r\n\r\n");
        connection.write_all(request.as_bytes()).await.expect("sent");
        connection
    }
}

/// Read `connection` until it says `text`, or until it ends without one.
async fn hears(connection: &mut TlsStream<TcpStream>, text: Option<&str>) -> String {
    let mut heard = String::new();
    while !text.is_some_and(|text| heard.contains(text)) {
        let mut piece = [0; 4096];
        match timeout(LONG, connection.read(&mut piece)).await.expect("in time") {
            Ok(read) if read > 0 => heard += &String::from_utf8_lossy(&piece[..read]),
            _ => {
                assert_eq!(text, None, "it ended: {heard}");
                break;
            }
        }
    }
    heard
}

fn run(test: impl Future<Output = ()>) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    runtime.expect("a runtime").block_on(test);
}

#[test]
fn arc_3_3_the_console_goes_on_through_a_restore_with_what_it_remembers() {
    run(async {
        let mut bench = Bench::new("part");
        let part = Part::new(&bench);
        let (tasks, shown) = part.part.remembered();
        bench = Bench::with(
            bench.leave(),
            (NAME, Files::default()),
            (tasks, shown, Default::default()),
        );
        part.put(&mut bench);
        bench.found(Cause::RecordAltered { entry: 1 });
        let eva = bench.enter("eva");
        let (go_on, goes_on) = channel::<()>();
        let waits = Box::new(move || {
            let _end = goes_on.recv_timeout(LONG);
        });
        *bench.world.happens.lock().expect("no panic") = Some(("backup", waits));
        let begun = body(&bench.give(&eva, ("POST", "/api/1/backups"), None));
        let task = begun["task"].as_str().expect("a task").to_owned();
        // The task changes while its page is open.
        let mut page = part.follows(&eva, &task).await;
        hears(&mut page, Some(r#""state":"running""#)).await;
        drop(go_on);
        hears(&mut page, Some(r#""state":"finished""#)).await;
        let path = format!("/api/1/tasks/{task}");
        let ended = body(&bench.ask(&eva, &path));
        let head = body(&bench.ask(&eva, "/api/1/record"))["head"].clone();
        // A restore: the same sessions, only the progress, and every change is busy.
        part.part.leave(true);
        assert_eq!(body(&bench.ask(&eva, &path)), ended);
        let refused = bench.give(&eva, ("POST", "/api/1/backups"), None);
        assert_eq!((refused.status, &body(&refused)["code"]), (409, &json!("ORN_ADM_BUSY")));
        // The program follows the installation again.
        let (tasks, shown) = part.part.remembered();
        let kept = (tasks, shown, Default::default());
        let mut bench = Bench::with(bench.leave(), (NAME, Files::default()), kept);
        part.put(&mut bench);
        bench.found(Cause::RecordAltered { entry: 1 });
        assert_eq!(body(&bench.ask(&eva, "/api/1/session"))["name"], "eva");
        // Only the memory of the console knows when it began, and what this browser saw of the record.
        assert_eq!(body(&bench.ask(&eva, &path)), ended);
        assert!(ended["started"].is_string());
        let review = bench.give(&eva, ("POST", "/api/1/record/review"), Some(json!({ "head": head })));
        assert_eq!(review.status, 204);
    });
}

/// What was typed to read a backup leaves the memory at a look of the program, and nobody has to ask for it.
#[test]
fn bkp_5_1_what_was_typed_for_a_restore_leaves_the_memory_while_the_program_runs() {
    let mut bench = Bench::new("part-forgets");
    let part = Part::new(&bench);
    part.put(&mut bench);
    let (eva, other) = (bench.enter("eva"), bench.enter("eva"));
    let file = orders::back_up(&bench, &eva);
    for browser in [&eva, &other] {
        assert_eq!(orders::check(&bench, browser, &file, None)["state"], "ready");
    }
    let shown = bench.behind.shown.clone();
    part.put(&mut bench);
    assert_eq!(shown.files(), 2, "both go on");
    assert_eq!(bench.give(&other, ("DELETE", "/api/1/session"), None).status, 204);
    part.put(&mut bench);
    assert_eq!(shown.files(), 1);
    bench.clock.advance(Duration::from_secs(30 * 60));
    part.put(&mut bench);
    assert_eq!(shown.files(), 0);
}

#[test]
fn adm_1_4_a_stop_ends_the_events_that_somebody_follows() {
    run(async {
        let mut bench = Bench::new("part-stops");
        let part = Part::new(&bench);
        part.put(&mut bench);
        let eva = bench.enter("eva");
        const TASK: &str = "7c1f4a90b2d84e6f9a035d1c8e72b640";
        let journal = json!({
            "version": 1, "task": TASK, "assistant": "backup", "steps": ["copy"], "parameters": {}, "actor": "ornis",
            "action": "backup", "target": {}, "expected_end": "2026-12-26T08:00:00.000Z", "interrupted": false,
            "progress": { "phase": "applying", "step": "copy" },
        });
        bench.write("task.json", journal.to_string().as_bytes());
        let mut page = part.follows(&eva, TASK).await;
        hears(&mut page, Some(r#""state":"running""#)).await;
        let address = part.there.lock().expect("no panic").expect("it listens");
        part.part.leave(false);
        drop(part);
        let last = hears(&mut page, None).await;
        assert!(!last.contains("event: task"), "nothing changed: {last}");
        assert_eq!(body(&bench.ask(&eva, "/api/1/session"))["name"], Value::Null);
        let mut tries = 0;
        while TcpStream::connect(address).await.is_ok() {
            tries += 1;
            assert!(tries < 500, "it still listens");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    });
}
