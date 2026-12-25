//! An authority that is hostile, broken or tired (NET-3.9).
#![allow(clippy::expect_used, reason = "ENG-1.2 forbids `expect` outside tests")]

mod support;

use ornis_acme::{Account, AcmeAuthority, AcmeClient, AcmeError, Answer, LONGEST_WAIT, OrderStep, wait_until};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use support::{HOST, Hostile, NOW, Records, Server, Way, chain, clock, directory, problem, request, with_header};

const NAME: &str = "data.company.example";

fn after(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(NOW + seconds)
}

struct Rig {
    server: Arc<Server>,
    client: AcmeClient,
}

impl Rig {
    fn new() -> Self {
        let server = Arc::new(Server::new(Records::default()));
        let client = AcmeClient::new(directory(), Arc::new(Way(Arc::clone(&server))), clock());
        Self { server, client }
    }

    fn with(hostile: Hostile) -> Self {
        let rig = Self::new();
        rig.server.set(hostile);
        rig
    }

    fn account(&self) -> Account {
        self.client.register(None).expect("an account")
    }

    fn instead(&self, path: &str, answers: &[Answer]) {
        let instead = answers.iter().map(|answer| (path.to_owned(), answer.clone())).collect();
        self.server.set(Hostile {
            instead,
            ..Hostile::default()
        });
    }
}

#[test]
fn net_3_9_a_directory_with_an_address_of_another_host_is_refused_and_nothing_more_is_asked() {
    let bad = [
        ("newNonce", "https://other.example/nonce"),
        ("newAccount", "http://authority.example/account"),
        ("newOrder", "https://authority.example:8443/order"),
        ("revokeCert", "https://authority.example.other.example/revoke"),
        ("keyChange", "https://127.0.0.1/key"),
        ("renewalInfo", "https://user@other.example/renewal"),
        ("newOrder", "file:///etc/passwd"),
    ];
    for (member, address) in bad {
        let rig = Rig::with(Hostile {
            directory: vec![(member.to_owned(), json!(address))],
            ..Hostile::default()
        });
        assert_eq!(rig.client.terms(), Err(AcmeError::Refused), "{member} {address}");
        assert_eq!(rig.client.register(None), Err(AcmeError::Refused), "{member} {address}");
        assert_eq!(
            rig.server.take_asked(),
            ["GET /directory", "GET /directory"],
            "{member} {address}"
        );
    }
}

#[test]
fn net_3_9_case_6l_the_terms_may_be_a_page_of_another_host_but_never_one_without_tls() {
    assert_eq!(
        Rig::new().client.terms(),
        Ok(Some("https://pages.example/terms/1".to_owned()))
    );
    let rig = |terms: &str| {
        Rig::with(Hostile {
            directory: vec![("meta".to_owned(), json!({"termsOfService": terms}))],
            ..Hostile::default()
        })
    };
    let page = "https://pages.example/terms?version=2#all";
    assert_eq!(rig(page).client.terms(), Ok(Some(page.to_owned())));
    let mail = "https://pages.example/@terms";
    assert_eq!(rig(mail).client.terms(), Ok(Some(mail.to_owned())));
    for user in [
        "https://known.example@other.example/",
        "https://a:b@other.example",
        "https://a@other.example?x",
        "https:///x",
    ] {
        assert_eq!(rig(user).client.terms(), Err(AcmeError::Refused), "{user}");
    }
    let long = format!("https://pages.example/{}", "a".repeat(1_100));
    let bad = [
        "http://pages.example/terms",
        "javascript:alert(1)",
        "data:text/html,terms",
        "",
        "https://",
        "https://a.example/\u{202e}",
        &long,
    ];
    for terms in bad {
        assert_eq!(rig(terms).client.terms(), Err(AcmeError::Refused), "{terms}");
    }
}

#[test]
fn net_3_9_an_order_at_another_host_is_refused_and_never_opened() {
    let rig = Rig::new();
    let account = rig.account();
    rig.server.set(Hostile {
        order_address: Some("https://other.example/order/0".to_owned()),
        ..Hostile::default()
    });
    assert_eq!(rig.client.order(&account, NAME, None), Err(AcmeError::Refused));
    rig.server.take_asked();
    let asked = rig.client.look(&account, "https://other.example/order/0");
    assert_eq!(asked, Err(AcmeError::Refused));
    assert!(rig.server.take_asked().iter().all(|asked| !asked.contains("/order")));
}

#[test]
fn net_3_9_an_address_of_another_host_or_that_is_none_in_any_answer_is_refused_and_never_opened() {
    // The library that reads the answers stops the program at an address that is none.
    let bad = [
        "https://other.example/x",
        "http://authority.example/x",
        "https://authority.example/%zz\u{7f}",
        "x",
        "",
    ];
    let bad = bad
        .into_iter()
        .chain(["https://authority.example/a b", "https://authority.example:99999/x"]);
    for address in bad {
        let order = json!({"status": "pending", "identifiers": [{"type": "dns", "value": NAME}],
            "authorizations": [format!("{HOST}/authorization/0")], "finalize": format!("{HOST}/finalize/0")});
        let change = |member: &str, value: serde_json::Value| {
            let mut order = order.clone();
            order[member] = value;
            order
        };
        let orders = [
            change("authorizations", json!([address])),
            change("finalize", json!(address)),
            change("certificate", json!(address)),
        ];
        for order in orders {
            let rig = Rig::new();
            let account = rig.account();
            let address_of_order = rig.client.order(&account, NAME, None).expect("an order");
            let body = order.to_string().into_bytes();
            let headers = vec![("replay-nonce".to_owned(), "bm9uY2U".to_owned())];
            rig.instead(
                "/order",
                &[Answer {
                    status: 200,
                    headers,
                    body,
                }],
            );
            rig.server.take_asked();
            let looked = rig.client.look(&account, &address_of_order);
            assert_eq!(looked, Err(AcmeError::Refused), "{order}");
            assert!(
                rig.server.take_asked().iter().all(|asked| !asked.contains("/x")),
                "{order}"
            );
        }
        // The same in the file of the orders.
        let rig = Rig::new();
        let account = rig.account();
        assert_eq!(rig.client.look(&account, address), Err(AcmeError::Refused), "{address}");
    }
}

#[test]
fn net_3_9_an_address_that_is_none_does_not_hide_in_an_answer_that_two_programs_read_differently() {
    let good = |path: &str| format!("{HOST}/{path}");
    let (nonce, account, order) = (good("nonce"), good("account"), good("order"));
    let directory = json!({"newNonce": nonce, "newAccount": account, "newOrder": order}).to_string();
    // Not a text, in a member that nobody reads.
    let broken = format!(r#"{{"newNonce":"https:*/x","newAccount":"{account}","newOrder":"{order}","meta":{{"x":""#);
    let mut broken = broken.into_bytes();
    broken.extend(b"\xe0\xe0\"}}");
    let hidden = [
        broken,
        json!(["https:*/x", account, order, null, null, null, null, {}])
            .to_string()
            .into_bytes(),
    ];
    for second in hidden {
        let answer = |body: &[u8]| Answer {
            status: 200,
            headers: vec![("replay-nonce".to_owned(), "bm9uY2U".to_owned())],
            body: body.to_vec(),
        };
        let rig = Rig::new();
        // The first one is that of the check of the directory, and the second one that of the library.
        rig.instead("/directory", &[answer(directory.as_bytes()), answer(&second)]);
        assert_eq!(rig.client.register(None), Err(AcmeError::Refused));
        assert_eq!(rig.server.take_asked(), ["GET /directory", "GET /directory"]);
    }
}

#[test]
fn net_3_9_the_account_has_its_own_key_and_no_mail_address() {
    let rig = Rig::new();
    let (first, second) = (rig.account(), rig.account());
    assert_ne!(first.key, second.key);
    let made = rig
        .server
        .payloads()
        .into_iter()
        .find(|payload| !payload["termsOfServiceAgreed"].is_null());
    let made = made.expect("an account was made");
    assert_eq!(made["termsOfServiceAgreed"], true);
    assert!(made["contact"].as_array().is_none_or(Vec::is_empty), "{made}");
}

#[test]
fn net_3_9_an_order_has_one_name() {
    let rig = Rig::new();
    let account = rig.account();
    rig.client.order(&account, NAME, None).expect("an order");
    let ordered = rig
        .server
        .payloads()
        .into_iter()
        .find(|payload| !payload["identifiers"].is_null());
    assert_eq!(
        ordered.expect("an order")["identifiers"],
        json!([{"type": "dns", "value": NAME}])
    );
}

#[test]
fn net_3_9_6_the_instant_until_which_the_authority_asks_to_wait_is_kept() {
    let waits = [
        ("120", after(120)),
        ("Fri, 15 Jan 2027 09:00:00 GMT", after(3600)),
        ("99999999999999999999999", after(LONGEST_WAIT.as_secs())),
        ("18446744073709551615", after(LONGEST_WAIT.as_secs())),
        ("Thu, 01 Jan 1970 00:00:00 GMT", after(0)),
    ];
    for (wait, until) in waits {
        let rig = Rig::new();
        let account = rig.account();
        rig.instead(
            "/order",
            &[with_header(problem(429, "rateLimited"), "retry-after", wait)],
        );
        assert_eq!(
            rig.client.order(&account, NAME, None),
            Err(AcmeError::Limit(until)),
            "{wait}"
        );
    }
    let rig = Rig::new();
    let account = rig.account();
    rig.instead("/order", &[problem(429, "rateLimited")]);
    assert_eq!(
        rig.client.order(&account, NAME, None),
        Err(AcmeError::Limit(after(3600)))
    );
}

#[test]
fn net_3_9_new_terms_are_told_apart_from_a_refusal() {
    let rig = Rig::new();
    let account = rig.account();
    let told = [
        (problem(403, "userActionRequired"), AcmeError::Terms),
        (problem(400, "accountDoesNotExist"), AcmeError::Terms),
        (problem(400, "rejectedIdentifier"), AcmeError::Refused),
        (problem(403, "caa"), AcmeError::Refused),
        (problem(500, "serverInternal"), AcmeError::Unreachable),
        (problem(503, "serverInternal"), AcmeError::Unreachable),
    ];
    for (answer, error) in told {
        rig.instead("/order", std::slice::from_ref(&answer));
        assert_eq!(rig.client.order(&account, NAME, None), Err(error), "{answer:?}");
    }
}

#[test]
fn net_3_9_an_answer_that_is_none_of_an_authority_is_no_answer() {
    let page = |status, body: &[u8]| Answer {
        status,
        headers: Vec::new(),
        body: body.to_vec(),
    };
    let elsewhere = with_header(page(302, b""), "location", "https://other.example/directory");
    for answer in [
        page(200, b"<html>"),
        page(200, b"{}"),
        page(200, b"\xff"),
        page(404, b""),
        elsewhere,
    ] {
        let rig = Rig::new();
        rig.instead("/directory", std::slice::from_ref(&answer));
        assert_eq!(rig.client.terms(), Err(AcmeError::Unreachable), "{answer:?}");
        assert_eq!(rig.server.take_asked().len(), 1, "no redirect is followed");
    }
    let rig = Rig::with(Hostile {
        is_silent: true,
        ..Hostile::default()
    });
    assert_eq!(rig.client.terms(), Err(AcmeError::Unreachable));
    assert_eq!(rig.client.register(None), Err(AcmeError::Unreachable));
}

#[test]
fn net_3_9_3_an_order_that_the_authority_does_not_have_is_gone_with_a_body_or_without() {
    let rig = Rig::new();
    let account = rig.account();
    let order = rig.client.order(&account, NAME, None).expect("an order");
    let bare = Answer {
        status: 404,
        ..Answer::default()
    };
    for answer in [problem(404, "malformed"), bare.clone()] {
        rig.instead("/order/", std::slice::from_ref(&answer));
        assert_eq!(rig.client.look(&account, &order), Err(AcmeError::Gone), "{answer:?}");
    }
    // Where no order is named, it is no authority.
    rig.instead("/order", &[bare]);
    assert_eq!(rig.client.order(&account, NAME, None), Err(AcmeError::Unreachable));
}

#[test]
fn net_3_9_an_authority_that_moves_an_address_is_found_again_without_a_new_start() {
    let gone = Answer {
        status: 404,
        ..Answer::default()
    };
    // With a document that says it, and with nothing at all, as every answer to a question for a number is.
    let moved = ("newOrder", "/order", "/other");
    let cases = [
        (moved, problem(404, "malformed")),
        (moved, gone.clone()),
        (("newNonce", "/nonce", "/number"), gone),
    ];
    for ((member, before, path), answer) in cases {
        let rig = Rig::new();
        let account = rig.account();
        rig.client.order(&account, NAME, None).expect("an order");
        rig.server.set(Hostile {
            instead: vec![(before.to_owned(), answer.clone())],
            directory: vec![(member.to_owned(), json!(format!("{HOST}{path}")))],
            ..Hostile::default()
        });
        rig.server.take_asked();
        let order = rig.client.order(&account, NAME, None);
        assert!(order.is_ok(), "{member}: {order:?} {:?}", rig.server.take_asked());
    }
}

#[test]
fn net_3_2_an_order_whose_name_can_be_proved_only_through_http_fails() {
    let rig = Rig::new();
    let account = rig.account();
    let order = rig.client.order(&account, NAME, None).expect("an order");
    let only_http = json!({"identifier": {"type": "dns", "value": NAME}, "status": "pending", "challenges":
        [{"type": "http-01", "url": format!("{HOST}/other"), "token": "t", "status": "pending"}]});
    let answer = Answer {
        status: 200,
        headers: vec![("replay-nonce".to_owned(), "bm9uY2U".to_owned())],
        body: only_http.to_string().into_bytes(),
    };
    rig.instead("/authorization", &[answer]);
    assert_eq!(rig.client.look(&account, &order), Ok(OrderStep::Failed));
}

#[test]
fn net_3_10_a_new_certificate_says_which_it_replaces_and_a_refusal_of_that_is_not_one_of_the_name() {
    let rig = Rig::new();
    let account = rig.account();
    let current = chain(NAME);
    rig.client.order(&account, NAME, Some(&current)).expect("an order");
    let replaced = rig
        .server
        .payloads()
        .into_iter()
        .find_map(|payload| payload["replaces"].as_str().map(str::to_owned));
    assert_eq!(replaced, ornis_acme::mark_of(&current));

    // One without windows of renewal does not know the member.
    let rig = Rig::with(Hostile {
        directory: vec![("renewalInfo".to_owned(), json!(null))],
        ..Hostile::default()
    });
    let account = rig.account();
    rig.client
        .order(&account, NAME, Some(&current))
        .expect("an order without it");
    assert_eq!(rig.client.window(&current), Ok(None));
}

#[test]
fn net_3_10_whatever_an_authority_says_of_the_certificate_that_is_replaced_the_order_is_made() {
    let current = chain(NAME);
    let bare = Answer {
        status: 404,
        ..Answer::default()
    };
    let said = [
        problem(409, "alreadyReplaced"),
        problem(400, "malformed"),
        problem(404, "malformed"),
        problem(500, "serverInternal"),
        bare,
    ];
    for answer in said {
        let rig = Rig::with(Hostile {
            replacing: Some(answer.clone()),
            ..Hostile::default()
        });
        let account = rig.account();
        let order = rig.client.order(&account, NAME, Some(&current));
        assert!(order.is_ok(), "{answer:?}: {order:?}");
    }
    // A limit is of the door, and is kept.
    let rig = Rig::with(Hostile {
        replacing: Some(with_header(problem(429, "rateLimited"), "retry-after", "60")),
        ..Hostile::default()
    });
    let account = rig.account();
    assert_eq!(
        rig.client.order(&account, NAME, Some(&current)),
        Err(AcmeError::Limit(after(60)))
    );
}

#[test]
fn net_3_10_the_window_and_when_it_is_asked_again_are_read() {
    let rig = Rig::new();
    let current = chain(NAME);
    let document = |start: &str, end: &str| {
        let window = json!({"suggestedWindow": {"start": start, "end": end}});
        Answer {
            status: 200,
            headers: Vec::new(),
            body: window.to_string().into_bytes(),
        }
    };
    let good = document("2027-02-01T00:00:00Z", "2027-02-03T00:00:00Z");
    rig.instead("/renewal", &[with_header(good.clone(), "retry-after", "7200")]);
    let window = rig.client.window(&current).expect("an answer").expect("a window");
    assert_eq!(
        window.end.duration_since(window.start).ok(),
        Some(Duration::from_secs(2 * 86_400))
    );
    assert_eq!(window.ask_again, Some(Duration::from_secs(7200)));
    let mark = ornis_acme::mark_of(&current).expect("a mark");
    assert_eq!(rig.server.take_asked().last(), Some(&format!("GET /renewal/{mark}")));

    let without_sense = [
        document("2027-02-03T00:00:00Z", "2027-02-01T00:00:00Z"),
        document("2027-02-01T00:00:00Z", "2027-02-01T00:00:00Z"),
        document("yesterday", "2027-02-01T00:00:00Z"),
        document("-9999-01-01T00:00:00Z", "9999-12-31T23:59:59Z"),
        problem(404, "malformed"),
        problem(500, "serverInternal"),
    ];
    for answer in without_sense {
        rig.instead("/renewal", std::slice::from_ref(&answer));
        let told = rig.client.window(&current);
        assert_eq!(told, Ok(None), "{}", String::from_utf8_lossy(&answer.body));
    }
    // One that begins before a system knows dates is only in the past.
    rig.instead("/renewal", &[document("0001-01-01T00:00:00Z", "2027-01-01T00:00:00Z")]);
    let window = rig.client.window(&current).expect("an answer").expect("a window");
    assert_eq!(window.start, SystemTime::UNIX_EPOCH);
    rig.instead("/renewal", &[document("0001-01-01T00:00:00Z", "0002-01-01T00:00:00Z")]);
    assert_eq!(rig.client.window(&current), Ok(None));
    rig.instead("/renewal", &[with_header(good, "retry-after", "99999999999999999999")]);
    let window = rig.client.window(&current).expect("an answer").expect("a window");
    assert_eq!(window.ask_again, Some(LONGEST_WAIT));
    rig.instead(
        "/renewal",
        &[with_header(problem(429, "rateLimited"), "retry-after", "60")],
    );
    assert_eq!(rig.client.window(&current), Err(AcmeError::Limit(after(60))));
}

#[test]
fn net_3_9_a_request_that_is_none_and_a_key_that_is_none_send_nothing() {
    let rig = Rig::new();
    let account = rig.account();
    rig.server.take_asked();
    let order = format!("{HOST}/order/0");
    assert_eq!(
        rig.client.finalize(&account, &order, "no request"),
        Err(AcmeError::Refused)
    );
    assert!(rig.server.take_asked().is_empty());
    let broken = Account {
        key: "no key".to_owned().into(),
        ..account
    };
    assert_eq!(
        rig.client.finalize(&broken, &order, &request(NAME)),
        Err(AcmeError::Refused)
    );
    assert_eq!(rig.server.take_asked(), ["GET /directory"]);
}

#[test]
fn net_3_9_what_retry_after_may_hold() {
    let now = after(0);
    let none = [
        "",
        " ",
        "-1",
        "1.5",
        "+3",
        "soon",
        "Fri, 15 Jan 2027 09:00:00 CET",
        "Fri, 32 Jan 2027 09:00:00 GMT",
        "Sun, 00 Mar 0000 00:00:00 GMT",
        "Fri, 15 Jan 2027 24:00:00 GMT",
    ];
    for text in none {
        assert_eq!(wait_until(text, now), None, "{text}");
    }
    assert_eq!(wait_until("Fri, 15 Jan 2027 08:00:00 GMT", now), Some(now));
    assert_eq!(
        wait_until("Mon, 01 Mar 2027 08:00:00 GMT", now),
        Some(after(45 * 86_400))
    );
    assert_eq!(
        wait_until("Fri, 31 Dec 9999 23:59:59 GMT", now),
        Some(now + LONGEST_WAIT)
    );
    assert_eq!(wait_until("Sat, 00 Jan 0000 00:00:00 GMT", now), None);
}
