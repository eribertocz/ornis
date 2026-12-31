//! The connections and the threads that nobody takes from those who work (ADM-1.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_console::{Given, Limits, Refusal};
use serde_json::json;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use support::listening::{LIMITS, LONG, Listening, cookies, listening, listening_with, rest, run};
use support::{Bench, HOST};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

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
            kept: 2,
            patience: LONG,
            ..LIMITS
        };
        let console = listening(limits).await;
        let _open = [console.connect().await, console.connect().await];
        let mut refused = tokio::net::TcpStream::connect(console.address)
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

/// A provider that does not answer holds the requests that ask it, and never the pages.
#[test]
fn adm_1_4_one_session_waits_with_six_requests_and_the_pages_wait_for_no_thread() {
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
                connections: 16,
                patience: LONG,
                ..LIMITS
            },
        )
        .await;
        let browser = console.bench.administrator();
        let request = format!(
            "GET /api/1/record HTTP/1.1\r\nhost: {HOST}\r\ncookie: {}\r\nconnection: close\r\n\r\n",
            cookies(&browser)
        );
        let mut waiting = Vec::new();
        for _ in 0..6 {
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
    });
}
