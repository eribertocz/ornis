//! The session of the console and the attacks of ADM-1.4.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole::{Administrator, Auditor, Reader};
use ornis_console::{Asked, HOURS_IN_ALL, WITHOUT_USE};
use std::time::Duration;
use support::{Bench, Browser, HOST, body, code, person, request, set, with_body, without};

const MINUTE: Duration = Duration::from_secs(60);
const REFUSED: &str = "ORN_ADM_ORIGIN_REFUSED";

/// The orders of an administrator that reach the program, one of each kind.
fn orders(browser: &Browser) -> [Asked; 3] {
    let answer = serde_json::json!({ "answer": "closed" });
    [
        browser.asks("POST", "/api/1/backups"),
        with_body(
            browser.asks("PUT", &format!("/api/1/notices/{}/answer", "1".repeat(32))),
            &answer,
        ),
        browser.asks("DELETE", "/api/1/session"),
    ]
}

#[test]
fn adm_1_4_case_10_a_change_of_another_name_of_the_domain_is_refused() {
    let bench = Bench::new();
    let browser = bench.administrator();
    // The browser sends the cookie of the session to every request of the same site: the origin alone tells them apart.
    let attacks: [(&str, &str); 9] = [
        ("origin", "https://data.acme.example:9443"),
        ("origin", "https://admin.acme.example"),
        ("origin", "http://admin.acme.example:7443"),
        ("origin", "https://admin.acme.example:7443.evil.example"),
        ("origin", "null"),
        ("host", "data.acme.example:9443"),
        ("host", "admin.acme.example"),
        ("host", "127.0.0.1:7443"),
        ("sec-fetch-site", "same-site"),
    ];
    for (name, value) in attacks {
        for mut asked in orders(&browser) {
            set(&mut asked, name, value);
            let answer = bench.console.answer(&asked);
            assert_eq!(
                (answer.status, code(&answer).as_str()),
                (403, REFUSED),
                "{name}: {value}"
            );
        }
    }
    for missing in ["origin", "host", "ornis-session"] {
        for mut asked in orders(&browser) {
            without(&mut asked, missing);
            let answer = bench.console.answer(&asked);
            assert_eq!(
                (answer.status, code(&answer).as_str()),
                (403, REFUSED),
                "without {missing}"
            );
        }
    }
    for wrong in ["", "x", &browser.token[1..], &"A".repeat(43)] {
        for mut asked in orders(&browser) {
            set(&mut asked, "ornis-session", wrong);
            assert_eq!(code(&bench.console.answer(&asked)), REFUSED, "{wrong}");
        }
    }
    for twice in ["origin", "host"] {
        for mut asked in orders(&browser) {
            asked.headers.push((twice.to_owned(), HOST.to_owned()));
            assert_eq!(code(&bench.console.answer(&asked)), REFUSED, "{twice} twice");
        }
    }
    assert_eq!(bench.done(), Vec::<String>::new());
    assert_eq!(bench.session(&browser)["name"], "Name of elena");
}

#[test]
fn adm_1_4_another_name_of_the_domain_reads_nothing_and_leads_to_nothing() {
    let bench = Bench::new();
    let browser = bench.administrator();
    for path in ["/api/1/session", "/api/1/installation", "/api/1/record"] {
        let mut asked = browser.asks("GET", path);
        set(&mut asked, "sec-fetch-site", "same-site");
        assert_eq!(code(&bench.console.answer(&asked)), REFUSED, "{path}");
        let mut asked = browser.asks("GET", path);
        set(&mut asked, "host", "evil.example:7443");
        assert_eq!(code(&bench.console.answer(&asked)), REFUSED, "{path}");
    }
    // The links that the browser itself opens go to the first screen, and end nothing.
    for path in ["/confirmation", "/sign-out"] {
        let mut asked = browser.asks("GET", path);
        set(&mut asked, "sec-fetch-site", "cross-site");
        assert_eq!(bench.console.answer(&asked).header("location"), Some("/"), "{path}");
    }
    assert_eq!(bench.program.state().ended, Vec::<Option<String>>::new());
    assert_eq!(bench.session(&browser)["name"], "Name of elena");
}

#[test]
fn adm_1_4_a_cookie_that_another_name_put_beside_the_own_one_opens_nothing() {
    let bench = Bench::new();
    let browser = bench.administrator();
    let mut asked = browser.asks("GET", "/api/1/session");
    asked
        .headers
        .push(("cookie".to_owned(), "__Host-ornis=chosen".to_owned()));
    let answer = bench.console.answer(&asked);
    assert_eq!(
        (answer.status, body(&answer)["session"].as_str()),
        (401, Some("absent"))
    );
}

#[test]
fn adm_1_4_the_cookies_have_the_rules_of_their_use() {
    let bench = Bench::new();
    let begun = bench.console.answer(&request("GET", "/sign-in"));
    let tied = begun.header("set-cookie").expect("a cookie");
    assert!(
        tied.starts_with("__Host-ornis-sign-in=") && tied.ends_with("SameSite=Lax; Max-Age=600"),
        "{tied}"
    );
    let mut browser = Browser::default();
    browser.take(&begun);
    bench.knows("code", person("elena", &[Administrator]));
    let entered = bench.console.answer(&bench.returns(&browser, &begun, "code"));
    let cookies: Vec<&String> = entered
        .headers
        .iter()
        .filter(|(name, _)| *name == "set-cookie")
        .map(|(_, value)| value)
        .collect();
    assert!(
        cookies[0].starts_with("__Host-ornis=") && cookies[0].ends_with("HttpOnly; SameSite=Strict"),
        "{cookies:?}"
    );
    assert!(cookies[1].ends_with("SameSite=Lax; Max-Age=0"), "{cookies:?}");
    // It goes on from the own origin of the console, with no script.
    let page = String::from_utf8(entered.body().to_vec()).expect("text");
    assert!(
        page.contains(r#"<meta http-equiv="refresh" content="0;url=/">"#) && !page.contains("<script"),
        "{page}"
    );
}

#[test]
fn adm_1_4_case_14_a_return_with_the_state_of_another_browser_is_refused() {
    let bench = Bench::new();
    bench.knows("mine", person("elena", &[Administrator]));
    let begin = || {
        let mut browser = Browser::default();
        let begun = bench.console.answer(&browser.asks("GET", "/sign-in"));
        browser.take(&begun);
        (browser, begun)
    };
    let ((mut victim, own), (_, of_another)) = (begin(), begin());
    let answer = bench.console.answer(&bench.returns(&victim, &of_another, "mine"));
    assert_eq!(answer.status, 400);
    victim.take(&answer);
    assert_eq!(bench.console.answer(&victim.asks("GET", "/api/1/session")).status, 401);
    // Without the cookie that ties it, and for a second time, neither.
    assert_eq!(
        bench
            .console
            .answer(&bench.returns(&Browser::default(), &own, "mine"))
            .status,
        400
    );
    let (browser, begun) = begin();
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &begun, "mine")).status,
        200
    );
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &begun, "mine")).status,
        400
    );
    // After 10 minutes.
    let (browser, begun) = begin();
    bench.clock.advance(MINUTE * 10);
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &begun, "mine")).status,
        400
    );
}

#[test]
fn adm_1_4_a_sign_in_never_keeps_the_session_that_the_browser_had() {
    let bench = Bench::new();
    let before = bench.administrator();
    let mut browser = before.clone();
    let begun = bench.console.answer(&browser.asks("GET", "/sign-in"));
    browser.take(&begun);
    bench.knows("again", person("elena", &[Administrator]));
    browser.take(&bench.console.answer(&bench.returns(&browser, &begun, "again")));
    assert_eq!(bench.session(&browser)["name"], "Name of elena");
    assert_eq!(bench.console.answer(&before.asks("GET", "/api/1/session")).status, 401);
}

#[test]
fn adm_1_4_case_19_a_page_that_only_refreshes_itself_does_not_keep_the_session() {
    let bench = Bench::new();
    let browser = bench.administrator();
    let mut refresh = browser.asks("GET", "/api/1/installation");
    set(&mut refresh, "ornis-background", "1");
    for _ in 0..29 {
        bench.clock.advance(MINUTE);
        assert_eq!(bench.console.answer(&refresh).status, 200);
    }
    bench.clock.advance(MINUTE * 2);
    let answer = bench.console.answer(&refresh);
    assert_eq!(
        (answer.status, body(&answer)["session"].as_str()),
        (401, Some("unused"))
    );
}

#[test]
fn adm_1_4_a_session_that_is_used_ends_after_8_hours() {
    let bench = Bench::new();
    let browser = bench.administrator();
    let mut passed = Duration::ZERO;
    while passed + WITHOUT_USE < HOURS_IN_ALL {
        bench.clock.advance(MINUTE * 29);
        passed += MINUTE * 29;
        assert_eq!(
            bench.console.answer(&browser.asks("GET", "/api/1/services")).status,
            200
        );
    }
    bench.clock.advance(HOURS_IN_ALL.saturating_sub(passed));
    let answer = bench.console.answer(&browser.asks("GET", "/api/1/services"));
    assert_eq!((answer.status, body(&answer)["session"].as_str()), (401, Some("ended")));
}

#[test]
fn adm_1_4_case_11_the_next_change_of_a_lowered_administrator_is_refused() {
    let bench = Bench::new();
    let browser = bench.administrator();
    assert_eq!(
        bench.console.answer(&browser.asks("POST", "/api/1/backups")).status,
        202
    );
    assert_eq!(bench.program.state().looks, 1);
    bench
        .program
        .state()
        .roles
        .insert("elena".to_owned(), Some(vec![Reader]));
    let answer = bench.console.answer(&browser.asks("POST", "/api/1/backups"));
    assert_eq!((answer.status, code(&answer)), (403, String::new()));
    assert_eq!(bench.done(), ["startBackup"]);
    // Without an answer of the provider nobody knows the role: nothing changes.
    bench.program.state().roles.clear();
    bench.program.state().is_away = true;
    assert_eq!(
        bench.console.answer(&browser.asks("POST", "/api/1/backups")).status,
        500
    );
    assert_eq!(bench.done(), ["startBackup"]);
}

#[test]
fn adm_1_4_case_15_a_session_that_the_program_ends_is_over() {
    let bench = Bench::new();
    let browser = bench.administrator();
    bench.program.state().roles.insert("elena".to_owned(), None);
    for asked in [
        browser.asks("GET", "/api/1/installation"),
        browser.asks("GET", "/api/1/session"),
    ] {
        let answer = bench.console.answer(&asked);
        assert_eq!((answer.status, body(&answer)["session"].as_str()), (401, Some("ended")));
    }
}

#[test]
fn adm_1_1_cases_1_and_24_each_role_sees_only_its_own() {
    let bench = Bench::new();
    let status = |browser: &Browser, path: &str| bench.console.answer(&browser.asks("GET", path)).status;
    let (reader, auditor) = (
        bench.enter(person("lucia", &[Reader])),
        bench.enter(person("vega", &[Auditor])),
    );
    let nobody = bench.enter(person("rojas", &[]));
    for browser in [&reader, &auditor, &nobody] {
        let mut browser = browser.clone();
        assert_eq!(
            (
                status(&browser, "/api/1/session"),
                status(&browser, "/api/1/installation")
            ),
            (200, 403)
        );
        let language = with_body(
            browser.asks("PUT", "/api/1/session/language"),
            &serde_json::json!({ "language": "en" }),
        );
        let chosen = bench.console.answer(&language);
        browser.take(&chosen);
        assert_eq!(
            (chosen.status, &bench.session(&browser)["language"]),
            (204, &"en".into())
        );
    }
    assert_eq!(
        (
            status(&reader, "/api/1/record"),
            status(&auditor, "/api/1/record"),
            status(&nobody, "/api/1/record")
        ),
        (403, 200, 403)
    );
    // Lowered while its page reads: refused at once, and its session says why.
    let elena = bench.administrator();
    bench
        .program
        .state()
        .roles
        .insert("elena".to_owned(), Some(vec![Auditor]));
    assert_eq!(
        (status(&elena, "/api/1/installation"), status(&elena, "/api/1/record")),
        (403, 200)
    );
    assert_eq!(bench.session(&elena)["roles"], serde_json::json!(["auditor"]));
}

#[test]
fn adm_2_6_case_21_signing_out_ends_both_sessions_and_a_link_of_another_page_ends_none() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let ended = |bench: &Bench| bench.program.state().ended.clone();
    assert_eq!(
        bench
            .console
            .answer(&browser.asks("GET", "/sign-out"))
            .header("location"),
        Some("/")
    );
    assert_eq!(
        (ended(&bench), bench.session(&browser)["name"].as_str()),
        (vec![], Some("Name of elena"))
    );
    let before = browser.clone();
    let answer = bench.console.answer(&browser.asks("DELETE", "/api/1/session"));
    assert_eq!(answer.status, 204);
    browser.take(&answer);
    for one in [&before, &browser] {
        assert_eq!(bench.console.answer(&one.asks("GET", "/api/1/session")).status, 401);
    }
    let left = bench.console.answer(&browser.asks("GET", "/sign-out"));
    assert_eq!(left.header("location"), Some("https://id.example/end"));
    assert_eq!(ended(&bench), [Some("sid-of-elena".to_owned())]);
    // Once.
    assert_eq!(
        bench
            .console
            .answer(&browser.asks("GET", "/sign-out"))
            .header("location"),
        Some("/")
    );
    assert_eq!(ended(&bench).len(), 1);
}

#[test]
fn exp_4_4_a_language_that_the_catalog_does_not_have_changes_nothing() {
    let bench = Bench::new();
    let browser = bench.administrator();
    for wrong in [
        serde_json::json!({ "language": "xx" }),
        serde_json::json!({}),
        serde_json::json!({ "language": "en", "more": 1 }),
        serde_json::json!("en"),
    ] {
        let answer = bench
            .console
            .answer(&with_body(browser.asks("PUT", "/api/1/session/language"), &wrong));
        assert_eq!(answer.status, 400, "{wrong}");
    }
    assert_eq!(bench.session(&browser)["language"], "es");
}

#[test]
fn eng_1_15_no_secret_is_in_a_line_an_address_or_a_problem() {
    let bench = Bench::new();
    let browser = bench.administrator();
    let mut asked = browser.asks("POST", "/api/1/backups");
    set(&mut asked, "origin", "https://evil.example");
    let refused = String::from_utf8(bench.console.answer(&asked).body().to_vec()).expect("text");
    let shown = format!(
        "{asked:?} {:?} {refused} {}",
        bench.console.answer(&asked),
        bench.program.state().lines.join("\n")
    );
    let secrets = browser.cookies.iter().map(|(_, value)| value).chain([&browser.token]);
    for secret in secrets {
        assert!(!shown.contains(secret.as_str()));
    }
    assert!(!shown.contains("enter-elena"));
}
