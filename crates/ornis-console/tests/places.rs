//! The connections and the threads that nobody takes from those who work (ADM-1.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole::Administrator;
use ornis_console::{Given, Held, Limits, Refusal};
use serde_json::json;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use support::listening::{LIMITS, LONG, Listening, NAME, cookies, listening, listening_with, rest, run};
use support::{Bench, Browser, HOST, TASK, person, task};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::client::TlsStream;

fn page(cookies: &str) -> String {
    format!("GET / HTTP/1.1\r\nhost: {HOST}\r\ncookie: {cookies}\r\n\r\n")
}

/// Ask again and again on one connection, for as long as `time`: whether it still answers then.
async fn lasts(console: &Listening, request: &str, time: Duration) -> bool {
    let mut connection = console.connect().await;
    let end = std::time::Instant::now() + time;
    while std::time::Instant::now() < end {
        let mut piece = [0; 8192];
        let sent = connection.write_all(request.as_bytes()).await;
        let read = timeout(LONG, connection.read(&mut piece)).await.expect("in time");
        if sent.is_err() || !matches!(read, Ok(1..)) {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    true
}

#[test]
fn adm_1_4_a_connection_without_a_session_lasts_for_a_moment_however_much_it_asks() {
    run(async {
        let limits = Limits {
            unknown: Duration::from_millis(500),
            patience: LONG,
            ..LIMITS
        };
        let console = listening(limits).await;
        let browser = console.bench.administrator();
        let time = Duration::from_millis(1600);
        assert!(!lasts(&console, &page(""), time).await);
        let session = format!(
            "GET /api/1/session HTTP/1.1\r\nhost: {HOST}\r\ncookie: {}\r\n\r\n",
            cookies(&browser)
        );
        assert!(lasts(&console, &session, time).await);
    });
}

#[test]
fn adm_1_4_the_last_places_are_of_the_devices_of_those_who_work() {
    run(async {
        let limits = Limits {
            connections: 4,
            of_one_address: 4,
            of_an_unknown: 4,
            kept: 2,
            patience: LONG,
            ..LIMITS
        };
        let console = listening(limits).await;
        let _open = [console.connect().await, console.connect().await];
        let mut refused = TcpStream::connect(console.address)
            .await
            .expect("the system accepts it");
        let mut nothing = Vec::new();
        let _reset = timeout(LONG, refused.read_to_end(&mut nothing))
            .await
            .expect("it is closed at once");
        assert_eq!(nothing, b"");
        // Somebody works with this device.
        let browser = console.bench.administrator();
        let mut asked = browser.asks("GET", "/api/1/session");
        asked.from = Some([127, 0, 0, 1].into());
        assert_eq!(console.bench.console.answer(&asked).status, 200);
        let mut served = console.connect().await;
        served
            .write_all(page("").replace("\r\n\r\n", "\r\nconnection: close\r\n\r\n").as_bytes())
            .await
            .expect("sent");
        assert!(rest(&mut served).await.contains(" 200 "));
    });
}

/// Read `connection` until what was `heard` has `text`.
async fn until(connection: &mut TlsStream<TcpStream>, heard: &mut String, text: &str) {
    while !heard.contains(text) {
        let mut piece = [0; 1024];
        let read = timeout(LONG, connection.read(&mut piece)).await.expect("in time");
        let read = read.expect("open");
        assert!(read > 0, "it ended: {heard}");
        *heard += &String::from_utf8_lossy(&piece[..read]);
    }
}

/// A provider that does not answer holds the requests that ask it, and never the pages.
#[test]
fn adm_1_4_one_person_waits_with_six_requests_whatever_its_sessions_and_the_pages_wait_for_no_thread() {
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let waits = gate.clone();
    let bench = Bench::with(move |_, _| {
        let is_open = waits.0.lock().expect("no panic");
        let _open = waits.1.wait_while(is_open, |is_open| !*is_open).expect("no panic");
        Ok::<_, Refusal>(Given::read(json!({})))
    });
    // As many threads as one session may take: none is left for a page.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .max_blocking_threads(6)
        .build();
    runtime.expect("a runtime").block_on(async {
        let console = listening_with(
            bench,
            Limits {
                of_one_address: 16,
                of_an_unknown: 16,
                connections: 16,
                patience: LONG,
                ..LIMITS
            },
        )
        .await;
        let (browser, other) = (console.bench.administrator(), console.bench.administrator());
        let ask = |browser: &Browser, path: &str| {
            let cookies = cookies(browser);
            format!("GET {path} HTTP/1.1\r\nhost: {HOST}\r\ncookie: {cookies}\r\nconnection: close\r\n\r\n")
        };
        let request = ask(&browser, "/api/1/record");
        // The events of a task wait for a free turn, and go on.
        let program = console.bench.program.clone();
        program.state().tasks.insert(TASK.to_owned(), task("running"));
        let mut events = console.connect().await;
        let stream = ask(&browser, &format!("/api/1/tasks/{TASK}/events"));
        events.write_all(stream.as_bytes()).await.expect("sent");
        let mut heard = String::new();
        until(&mut events, &mut heard, r#""state":"running""#).await;
        let mut waiting = Vec::new();
        for place in 0..6 {
            let request = ask(if place % 2 == 0 { &browser } else { &other }, "/api/1/record");
            let mut connection = console.connect().await;
            connection.write_all(request.as_bytes()).await.expect("sent");
            waiting.push(connection);
        }
        let mut answer = String::new();
        for _ in 0..100 {
            answer = timeout(LONG, console.says(&request)).await.expect("at once");
            if answer.contains(" 429 ") {
                break;
            }
        }
        assert!(
            answer.contains(" 429 ") && answer.contains(r#""status":429"#),
            "{answer}"
        );
        // What the browser itself opens says it with a page (ADM-1.9).
        let page_of_it = console.says(&ask(&other, "/confirmation")).await;
        assert!(
            page_of_it.contains(" 500 ") && page_of_it.contains("text/html") && page_of_it.contains("<h1>"),
            "{page_of_it}"
        );
        program.state().tasks.insert(TASK.to_owned(), task("finished"));
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let page = page("").replace("\r\n\r\n", "\r\nconnection: close\r\n\r\n");
        assert!(
            timeout(LONG, console.says(&page))
                .await
                .expect("at once")
                .contains(" 200 ")
        );
        *gate.0.lock().expect("no panic") = true;
        gate.1.notify_all();
        for mut connection in waiting {
            assert!(rest(&mut connection).await.contains(" 200 "));
        }
        until(&mut events, &mut heard, r#""state":"finished""#).await;
        assert_eq!(heard.matches("event: task").count(), 2, "{heard}");
    });
}

/// Whether the console takes one more connection now.
async fn is_taken(console: &Listening) -> bool {
    let connection = TcpStream::connect(console.address)
        .await
        .expect("the system accepts it");
    let name = rustls::pki_types::ServerName::try_from(NAME).expect("a name");
    let greeted = timeout(LONG, console.connector.connect(name, connection)).await;
    greeted.expect("in time").is_ok()
}

#[test]
fn adm_1_4_an_address_where_nobody_works_has_fewer_connections() {
    run(async {
        let limits = Limits {
            connections: 6,
            of_one_address: 5,
            of_an_unknown: 2,
            patience: LONG,
            ..LIMITS
        };
        let console = listening(limits).await;
        let mut open = vec![console.connect().await, console.connect().await];
        assert!(!is_taken(&console).await);
        // Whoever has no role works with nothing.
        for (name, roles, expected) in [("rojas", &[][..], false), ("elena", &[Administrator], true)] {
            let browser = console.bench.enter(person(name, roles));
            let mut asked = browser.asks("GET", "/api/1/session");
            asked.from = Some([127, 0, 0, 1].into());
            assert_eq!(console.bench.console.answer(&asked).status, 200);
            assert_eq!(is_taken(&console).await, expected, "{name}");
        }
        for _ in 0..2 {
            open.push(console.connect().await);
        }
    });
}

/// The provider takes longer than a connection without a session lasts: who asked has its answer.
#[test]
fn adm_1_4_a_connection_is_not_cut_while_its_answer_is_made() {
    run(async {
        let limits = Limits {
            unknown: Duration::from_millis(200),
            patience: LONG,
            ..LIMITS
        };
        let console = listening(limits).await;
        let slow = console.bench.program.state().slow.clone();
        let (hold, release) = (Arc::new(Mutex::new(())), Arc::new(Condvar::new()));
        let (held, released) = (hold.clone(), release.clone());
        let (is_held, holds) = std::sync::mpsc::channel();
        let holding = std::thread::spawn(move || {
            let _waits = slow.write().expect("no panic");
            let held = held.lock().expect("no panic");
            is_held.send(()).expect("the test listens");
            drop(released.wait(held).expect("no panic"));
        });
        holds.recv().expect("it holds");
        let mut connection = console.connect().await;
        let request = format!("GET /sign-in HTTP/1.1\r\nhost: {HOST}\r\nconnection: close\r\n\r\n");
        connection.write_all(request.as_bytes()).await.expect("sent");
        // Five times as long as it lasts.
        tokio::time::sleep(Duration::from_secs(1)).await;
        drop(hold.lock().expect("no panic"));
        release.notify_all();
        let answer = rest(&mut connection).await;
        assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
        holding.join().expect("no panic");
    });
}

/// Nobody asks for anything, and what a session kept leaves the memory all the same.
#[test]
fn pri_6_what_a_session_keeps_is_forgotten_while_nobody_asks() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build();
    runtime.expect("a runtime").block_on(async {
        let console = listening(LIMITS).await;
        let kept = Arc::new("the tokens of a provider");
        let mut elena = person("elena", &[Administrator]);
        elena.held = Some(Held::new(kept.clone()));
        let _browser = console.bench.enter(elena);
        console.bench.program.state().codes.clear();
        assert_eq!(Arc::strong_count(&kept), 2);
        console.bench.clock.advance(ornis_console::WITHOUT_USE);
        tokio::time::sleep(Duration::from_secs(6)).await;
        assert_eq!(Arc::strong_count(&kept), 1);
    });
}
