//! The page as a device receives it, over TLS and from the network (NET-4.4, NET-4.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_catalog::{Catalogs, Key, Language, Message};
use ornis_pause_page::{EACH, LIMIT, LONGEST_HEAD, PLACES};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use support::{HOST, Served, maintenance, paused};

/// The text of `key` in the language `code`, for a task that goes on until 03:10 in La Paz.
fn text(code: &str, key: Key) -> String {
    let language = Language::of_code(code).expect("a language");
    let catalogs = Catalogs::read().expect("catalogs");
    let message = Message::new(key).with("time", "03:10").with("zone", "America/La_Paz");
    catalogs.of(language).expect("a catalog").render(&message)
}

/// The value of the header `name` of `answer`.
fn header<'answer>(answer: &'answer str, name: &str) -> Option<&'answer str> {
    let head = answer.split("\r\n\r\n").next()?;
    let mut lines = head.lines().filter_map(|line| line.split_once(": "));
    lines.find_map(|(key, value)| key.eq_ignore_ascii_case(name).then_some(value))
}

#[test]
fn net_4_7_case_14c_every_path_and_method_has_the_page_with_a_valid_certificate_and_503() {
    let served = Served::start(&paused());
    let first = served.ask("GET / HTTP/1.1\r\nHost: tejidos.local\r\n\r\n");
    assert!(first.starts_with("HTTP/1.1 503 Service Unavailable\r\n"), "{first}");
    for code in ["es", "en"] {
        assert!(first.contains(&text(code, Key::PAGE_PAUSED_TITLE)), "{code}");
    }
    let length = first.split_once("\r\n\r\n").expect("a head").1.len();
    assert_eq!(header(&first, "content-length"), Some(length.to_string().as_str()));
    for request in [
        "GET /oauth/callback?code=x HTTP/1.1\r\n\r\n",
        "POST /api/query HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello",
        "OPTIONS * HTTP/1.1\r\n\r\n",
        "GET /../../root HTTP/1.0\r\n\r\n",
        "\u{1}\u{2} nothing of HTTP\r\n\r\n",
    ] {
        assert_eq!(served.ask(request), first, "{request:?}");
    }
    let head = served.ask("HEAD / HTTP/1.1\r\n\r\n");
    assert!(first.starts_with(&head) && head.ends_with("\r\n\r\n"));
}

#[test]
fn net_4_4_case_7_the_page_has_no_script_no_cookie_and_nothing_of_another_address() {
    for shown in [paused(), maintenance("03:10", "America/La_Paz")] {
        let served = Served::start(&shown);
        let answer = served.ask("GET / HTTP/1.1\r\nCookie: session=x\r\n\r\n");
        let lower = answer.to_ascii_lowercase();
        for forbidden in [
            "set-cookie",
            "<script",
            "serviceworker",
            "javascript:",
            "<img",
            "<link",
            "@import",
            "url(",
        ] {
            assert!(!lower.contains(forbidden), "{forbidden}");
        }
        let policy = header(&answer, "content-security-policy").expect("a policy");
        assert!(policy.starts_with("default-src 'none'; style-src 'sha256-") && !policy.contains("unsafe"));
        assert_eq!(header(&answer, "cache-control"), Some("no-store"));
        // The console is the only address, and the names of the marks open nothing.
        let addresses: Vec<&str> = answer
            .split("href=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert_eq!(addresses, ["https://tejidos-admin.local:7443/"; 2]);
    }
}

#[test]
fn adm_3_1_during_a_task_the_page_says_until_when_with_the_zone() {
    let served = Served::start(&maintenance("03:10", "America/La_Paz"));
    let answer = served.ask("GET / HTTP/1.1\r\n\r\n");
    for (code, level) in [("es", 1), ("en", 2)] {
        let title = text(code, Key::PAGE_MAINTENANCE_TITLE);
        assert!(title.contains("03:10") && answer.contains(&format!("<h{level}>{title}</h{level}>")));
        assert!(answer.contains(&text(code, Key::PAGE_MAINTENANCE_ZONE)), "{code}");
    }
}

#[test]
fn prc_3_2_the_page_of_a_pause_has_no_hour() {
    let served = Served::start(&paused());
    let answer = served.ask("GET / HTTP/1.1\r\n\r\n");
    let body = answer.split_once("<body>").expect("a body").1;
    assert!(
        !body.contains("America/La_Paz") && !body.contains("maintenance"),
        "{body}"
    );
}

#[test]
fn net_4_7_case_14d_who_says_nothing_or_too_much_is_let_go_in_its_time() {
    let served = Served::start(&paused());
    let began = Instant::now();
    // One that opens a connection and says nothing, and one whose head never ends.
    let mut silent = served.connect();
    let mut slow = served.connect();
    slow.write_all(b"\x16\x03\x01").expect("sent");
    let mut byte = [0];
    for connection in [&mut silent, &mut slow] {
        connection.set_read_timeout(Some(LIMIT * 3)).expect("a limit");
        assert!(matches!(connection.read(&mut byte), Ok(0) | Err(_)));
    }
    assert!(began.elapsed() < LIMIT * 2, "{:?}", began.elapsed());
    let endless = "x".repeat(4 * LONGEST_HEAD);
    assert!(served.ask(&endless).starts_with("HTTP/1.1 503"));
}

#[test]
fn net_4_7_case_14d_no_more_connections_than_its_places_and_none_takes_those_of_the_others() {
    let served = Served::start(&paused());
    let is_closed = |connection: &mut TcpStream| {
        connection
            .set_read_timeout(Some(Duration::from_millis(500)))
            .expect("a limit");
        match connection.read(&mut [0]) {
            Ok(0) => true,
            Err(error) => error.kind() == std::io::ErrorKind::ConnectionReset,
            Ok(_) => false,
        }
    };
    // This one device has its places, and the next one is closed at once.
    let mut held: Vec<TcpStream> = (0..EACH).map(|_| served.connect()).collect();
    assert!(is_closed(&mut served.connect()));
    assert!(!is_closed(held.last_mut().expect("one")));
    // Another device is answered meanwhile.
    #[cfg(target_os = "linux")]
    assert!(
        served
            .ask_from([127, 0, 0, 2], "GET / HTTP/1.1\r\n\r\n")
            .starts_with("HTTP/1.1 503")
    );
    drop(held);
    let answered = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        served
            .try_ask("GET / HTTP/1.1\r\n\r\n")
            .is_ok_and(|answer| answer.starts_with("HTTP/1.1 503"))
    });
    assert!(answered && PLACES > EACH);
}

#[test]
fn net_4_7_the_port_is_free_as_soon_as_the_program_ends_or_is_killed() {
    for is_killed in [false, true] {
        let mut served = Served::start(&paused());
        // Also with connections that were answered and that are open.
        assert!(served.ask("GET / HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 503"));
        let open = served.connect();
        let code = if is_killed { served.kill() } else { served.stop() };
        assert_eq!(code == Some(0), !is_killed, "{code:?}");
        let next = std::net::TcpListener::bind(served.address);
        assert!(next.is_ok(), "{next:?}");
        drop(open);
    }
}

#[test]
fn net_4_7_without_its_certificate_or_with_a_wrong_setting_nothing_is_served() {
    let wrong = |name: &str, value: &str| {
        let mut shown = paused();
        shown.insert(name.to_owned(), value.to_owned());
        Served::fails(&shown)
    };
    for (name, value) in [
        ("ORNIS_PAUSE_KEY", "/nothing/here"),
        ("ORNIS_PAUSE_CONSOLE", "a.local/\"><script>"),
        ("ORNIS_PAUSE_UNTIL", "25:00"),
    ] {
        let said = wrong(name, value);
        assert!(said.contains("pause-page") && !said.contains("script"), "{said}");
    }
    assert_eq!(HOST, "tejidos.local");
}
