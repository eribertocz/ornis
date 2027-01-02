//! Port 80 of the name of Ceyx (NET-4.5): the root, its guide, and nothing else.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/callers.rs"]
mod callers;

use callers::{installation, root_of};
use ornis::network::guide::Guide;
use ornis::network::root_file::{LONGEST_REQUEST, Reply, RootServer, ServedRoot, reply_to};
use ornis_authority::{fingerprint_text, sha256_fingerprint};
use ornis_catalog::{Catalogs, Language};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

/// What the port 80 at `address` answers to `request`.
fn answer(address: SocketAddr, request: &[u8]) -> Vec<u8> {
    let mut connection = TcpStream::connect(address).expect("connected");
    connection.write_all(request).expect("sent");
    let mut answer = Vec::new();
    let _until_the_end = connection.read_to_end(&mut answer);
    answer
}

#[test]
fn net_4_5_only_the_root_is_served_and_no_other_path() {
    let root = root_of(&installation());
    let served = ServedRoot::default();
    let server = RootServer::start((Ipv4Addr::LOCALHOST, 0).into(), served.clone()).expect("served");
    let address = server.address();
    let get = |path: &str| {
        answer(
            address,
            format!("GET {path} HTTP/1.1\r\nHost: tejidos.local\r\n\r\n").as_bytes(),
        )
    };
    let status = |answer: &[u8]| String::from_utf8_lossy(answer).split(' ').nth(1).map(str::to_owned);
    assert_eq!(status(&get("/root")).as_deref(), Some("404"), "before there is a root");
    served.set(root.der());
    let answered = get("/root");
    let text = String::from_utf8_lossy(&answered).into_owned();
    assert!(text.starts_with("HTTP/1.1 200 OK\r\n"), "{text}");
    assert!(text.contains("Content-Type: application/x-x509-ca-cert\r\n"));
    assert!(answered.ends_with(root.der()));
    for path in [
        "/",
        "/guide/",
        "/guide.html",
        "/root/",
        "/ROOT",
        "/root/../key",
        "//root",
        "http://tejidos.local/root",
        "*",
    ] {
        let answered = get(path);
        assert_eq!(status(&answered).as_deref(), Some("404"), "{path}");
        assert!(
            !String::from_utf8_lossy(&answered).contains("Location"),
            "no redirection"
        );
    }
    let posted = answer(address, b"POST /root HTTP/1.1\r\nContent-Length: 3\r\n\r\nabc");
    assert_eq!(status(&posted).as_deref(), Some("405"));
    // The first bytes of TLS, and a head without an end.
    assert_eq!(
        answer(address, b"\x16\x03\x01\x02\x00\x01\x00\r\n\r\n")[..13],
        b"HTTP/1.1 400 "[..]
    );
    assert!(answer(address, &vec![b'a'; LONGEST_REQUEST]).is_empty());
}

#[test]
fn net_4_5_many_connections_leave_the_server_whole_and_it_closes_its_port() {
    let served = ServedRoot::default();
    served.set(root_of(&installation()).der());
    let server = RootServer::start((Ipv4Addr::LOCALHOST, 0).into(), served).expect("served");
    let address = server.address();
    let held: Vec<TcpStream> = (0..40)
        .map(|_| TcpStream::connect(address).expect("connected"))
        .collect();
    std::thread::sleep(Duration::from_millis(500));
    drop(held);
    std::thread::sleep(Duration::from_millis(500));
    assert!(answer(address, b"GET /root HTTP/1.1\r\n\r\n").starts_with(b"HTTP/1.1 200 "));
    drop(server);
    assert!(TcpStream::connect(address).is_err(), "its port is closed");
}

#[test]
fn net_4_5_what_each_request_is_answered() {
    let root = |is_head| Reply::Root { is_head };
    let guide = |is_head, code| Reply::Guide {
        is_head,
        language: Language::of_code(code).expect("a language"),
    };
    for (line, reply) in [
        ("GET /root HTTP/1.1\r\n", root(false)),
        ("GET /root?a=1 HTTP/1.0\r\n", root(false)),
        ("HEAD /root HTTP/1.1\r\n", root(true)),
        ("GET /guide HTTP/1.1\r\n", guide(false, "en")),
        (
            "GET /guide?a=1 HTTP/1.1\r\nHost: x\r\nACCEPT-language:es-BO,en;q=0.5\r\n\r\n",
            guide(false, "es"),
        ),
        ("HEAD /guide HTTP/1.0\r\nAccept-Language: fr\r\n\r\n", guide(true, "en")),
        // What comes after the head, and what is no text, say nothing.
        ("GET /guide HTTP/1.1\r\n\r\nAccept-Language: es\r\n", guide(false, "en")),
        ("GET /guide HTTP/1.1\r\nAccept-Language\r\n\r\n", guide(false, "en")),
        ("GET /root", Reply::Malformed),
        ("GET  /root HTTP/1.1\r\n", Reply::Malformed),
        ("GET /root HTTP/2\r\n", Reply::Malformed),
        ("GET /root HTTP/1.1 x\r\n", Reply::Malformed),
        ("get /root HTTP/1.1\r\n", Reply::NotAllowed),
        ("OPTIONS * HTTP/1.1\r\n", Reply::NotAllowed),
        ("CONNECT example.com:443 HTTP/1.1\r\n", Reply::NotAllowed),
        ("", Reply::Malformed),
    ] {
        assert_eq!(reply_to(line.as_bytes()), reply, "{line}");
    }
}

/// A server with the root of an invented installation and its guide.
fn guided(styles: &str) -> (RootServer, ServedRoot) {
    let guide = Guide::new(&Catalogs::read().expect("the catalogs"), styles);
    let served = ServedRoot::default().guided_by(Arc::new(guide));
    let server = RootServer::start((Ipv4Addr::LOCALHOST, 0).into(), served.clone()).expect("served");
    (server, served)
}

/// The head and the body of what `address` answers to a browser that asks for `/guide` with `language`.
fn guide_in(address: SocketAddr, (method, language): (&str, &str)) -> (String, String) {
    let request = format!("{method} /guide HTTP/1.1\r\nHost: tejidos.local\r\nAccept-Language: {language}\r\n\r\n");
    let answered = String::from_utf8(answer(address, request.as_bytes())).expect("text");
    let (head, body) = answered.split_once("\r\n\r\n").expect("a head");
    (head.to_owned(), body.to_owned())
}

#[test]
fn net_4_5_case_10_the_guide_is_there_with_the_root_in_the_language_of_the_browser() {
    let (server, served) = guided("main{color:CanvasText}");
    let address = server.address();
    assert!(
        guide_in(address, ("GET", "es")).0.starts_with("HTTP/1.1 404 "),
        "no root yet"
    );
    served.set(root_of(&installation()).der());
    for (language, code, title) in [
        ("es-BO", "es", "Prepare este dispositivo"),
        ("en", "en", "Prepare this device"),
        ("fr", "en", "Prepare this device"),
    ] {
        let (head, body) = guide_in(address, ("GET", language));
        assert!(
            head.starts_with("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n"),
            "{head}"
        );
        assert!(head.contains(&format!("Content-Length: {}\r\n", body.len())), "{head}");
        assert!(body.contains(&format!("<html lang=\"{code}\">")) && body.contains(&format!("<h1>{title}</h1>")));
        for system in ["Android", "Windows"] {
            assert!(body.contains(system), "{system}");
        }
        // Nothing of the text is code, and every key has its words.
        assert!(!body.contains("&lt;") && !body.contains("page.guide"), "{body}");
        let (only, none) = guide_in(address, ("HEAD", language));
        assert_eq!((only, none.as_str()), (head, ""));
    }
}

#[test]
fn net_4_5_and_net_2_4_the_guide_has_no_script_no_fingerprint_and_nothing_of_another_address() {
    let root = root_of(&installation());
    let (server, served) = guided("main{color:CanvasText}");
    served.set(root.der());
    let fingerprint = fingerprint_text(&sha256_fingerprint(&root));
    for language in ["es", "en"] {
        let (head, body) = guide_in(server.address(), ("GET", language));
        let lower = body.to_lowercase();
        let refused = [
            "<script",
            "javascript:",
            " onclick",
            " onload",
            " onerror",
            "http-equiv",
            "<form",
            "<iframe",
            "<img",
            "<link",
        ];
        let found: Vec<_> = refused.into_iter().filter(|refused| lower.contains(refused)).collect();
        assert!(found.is_empty(), "{found:?}");
        let links = body
            .split("href=\"")
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap_or_default());
        assert!(links.clone().count() > 0 && links.clone().all(|link| link == "/root"));
        let plain = fingerprint.replace(':', "");
        for secret in [
            fingerprint.as_str(),
            &plain,
            &plain.to_lowercase(),
            &fingerprint[..11],
            "tejidos",
        ] {
            assert!(!body.contains(secret) && !head.contains(secret), "{secret}");
        }
        assert!(
            head.contains("Content-Security-Policy: default-src 'none'; style-src 'sha256-"),
            "{head}"
        );
        assert!(!head.contains("Set-Cookie") && head.contains("Cache-Control: no-store"));
    }
}

#[test]
fn net_2_4_case_15_the_guide_says_to_compare_the_code_of_elsewhere_and_to_stop() {
    let guide = Guide::new(&Catalogs::read().expect("the catalogs"), "");
    for (code, stop, elsewhere) in [
        (
            "en",
            "<b>stop</b>",
            "the code of your invitation, or of the screen of Ornis",
        ),
        (
            "es",
            "<b>no siga</b>",
            "al código de su invitación, o al de la pantalla de Ornis",
        ),
    ] {
        let page = guide.page(Language::of_code(code).expect("a language"));
        let page = String::from_utf8_lossy(page);
        // Once for each system.
        assert_eq!(
            (page.matches(stop).count(), page.matches(elsewhere).count()),
            (2, 2),
            "{page}"
        );
    }
}

#[test]
fn net_4_5_what_a_person_wrote_in_a_request_is_never_answered_back() {
    let (server, served) = guided("");
    served.set(root_of(&installation()).der());
    let asked = "GET /guide?x=%3Cscript%3Emarker HTTP/1.1\r\nHost: marker.example\r\nAccept-Language: marker\r\nCookie: marker\r\n\r\n";
    for path in ["/guide", "/root", "/marker"] {
        let answered = answer(server.address(), asked.replacen("/guide", path, 1).as_bytes());
        assert!(!String::from_utf8_lossy(&answered).contains("marker"), "{path}");
    }
}
