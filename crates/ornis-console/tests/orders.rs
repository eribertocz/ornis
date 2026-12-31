//! An order is carried out once (ADM-1.7), and one that needs a fresh sign-in only after it (ADM-1.8).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole::{Administrator, Reader};
use ornis_console::{Answer, Asked, Given, Refusal};
use serde_json::{Value, json};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{Bench, Browser, TASK, body, code, does, person, request, set, task};

const MINUTE: Duration = Duration::from_secs(60);
const LINK: &str = "/api/1/people/lucia/registration";

fn identifier(asked: &Asked) -> String {
    asked.header("ornis-order").expect("an order").to_owned()
}

/// What the browser is told of the order `order`.
fn outcome(bench: &Bench, browser: &Browser, order: &str) -> Value {
    body(
        &bench
            .console
            .answer(&browser.asks("GET", &format!("/api/1/orders/{order}"))),
    )
}

#[test]
fn adm_1_7_case_17_an_order_sent_twice_is_carried_out_once() {
    let bench = Bench::new();
    let browser = bench.administrator();
    bench.program.state().tasks.insert(TASK.to_owned(), task("running"));
    let asked = browser.asks("POST", "/api/1/backups");
    let (first, second) = (bench.console.answer(&asked), bench.console.answer(&asked));
    assert_eq!((first.status, second.status), (202, 202));
    assert_eq!((body(&first), body(&second)), (task("running"), task("running")));
    assert_eq!(bench.done(), ["startBackup"]);
    let known = outcome(&bench, &browser, &identifier(&asked));
    assert_eq!(known, json!({ "state": "accepted", "task": TASK, "problem": null }));
    // The same identifier with another order.
    let mut other = browser.asks("PUT", "/api/1/pause");
    set(&mut other, "ornis-order", &identifier(&asked));
    let answer = bench.console.answer(&other);
    assert_eq!((answer.status, code(&answer).as_str()), (409, "ORN_ADM_ORDER_REFUSED"));
    // From another session, also with the same order.
    let another = bench.enter(person("tomas", &[Administrator]));
    let mut stolen = another.asks("POST", "/api/1/backups");
    set(&mut stolen, "ornis-order", &identifier(&asked));
    assert_eq!(code(&bench.console.answer(&stolen)), "ORN_ADM_ORDER_REFUSED");
    let path = format!("/api/1/orders/{}", identifier(&asked));
    assert_eq!(bench.console.answer(&another.asks("GET", &path)).status, 403);
    assert_eq!(bench.done(), ["startBackup"]);
    // Nobody knows one that never came.
    assert_eq!(outcome(&bench, &browser, &"0".repeat(32))["state"], "unknown");
}

#[test]
fn adm_1_7_case_17b_an_order_is_pending_until_it_is_accepted() {
    let ((begun, has_begun), (go_on, goes_on)) = (channel(), channel::<()>());
    let (begun, goes_on) = (Mutex::new(begun), Mutex::new(goes_on));
    let bench = Bench::with(move |call, fresh| {
        begun.lock().expect("no panic").send(()).expect("somebody waits");
        goes_on
            .lock()
            .expect("no panic")
            .recv()
            .expect("somebody lets it go on");
        does(call, fresh)
    });
    let browser = bench.administrator();
    bench.program.state().tasks.insert(TASK.to_owned(), task("running"));
    let asked = browser.asks("POST", "/api/1/backups");
    let console = bench.console.clone();
    let order = {
        let asked = asked.clone();
        std::thread::spawn(move || console.answer(&asked))
    };
    has_begun.recv().expect("it begins");
    assert_eq!(
        outcome(&bench, &browser, &identifier(&asked)),
        json!({ "state": "pending", "task": null, "problem": null })
    );
    // The same order meanwhile waits for the first one, and does nothing.
    let console = bench.console.clone();
    let again = {
        let asked = asked.clone();
        std::thread::spawn(move || console.answer(&asked))
    };
    go_on.send(()).expect("it waits");
    let (first, second) = (order.join().expect("no panic"), again.join().expect("no panic"));
    assert_eq!((first.status, second.status), (202, 202));
    assert_eq!(outcome(&bench, &browser, &identifier(&asked))["state"], "accepted");
    assert_eq!(bench.done(), ["startBackup"]);
}

#[test]
fn adm_1_7_case_17b_the_outcome_of_a_refused_order_has_its_code_and_its_task() {
    let holds = json!({ "task": TASK, "kind": "backup", "expected_end": null, "zone": "UTC" });
    let busy = holds.clone();
    let bench = Bench::with(move |_, _| Err(Refusal::busy(Some(busy.clone()))));
    let browser = bench.administrator();
    let asked = browser.asks("POST", "/api/1/backups");
    let answer = bench.console.answer(&asked);
    assert_eq!((answer.status, code(&answer).as_str()), (409, "ORN_ADM_BUSY"));
    let known = outcome(&bench, &browser, &identifier(&asked));
    assert_eq!(
        (known["state"].as_str(), &known["problem"]["code"]),
        (Some("refused"), &json!("ORN_ADM_BUSY"))
    );
    assert_eq!(known["problem"]["task"], holds);
}

#[test]
fn adm_1_7_an_order_whose_work_broke_is_never_left_pending() {
    let bench = Bench::with(|_, _| std::panic::resume_unwind(Box::new("broken")));
    let browser = bench.administrator();
    let asked = browser.asks("POST", "/api/1/backups");
    let console = bench.console.clone();
    let sent = asked.clone();
    assert!(std::thread::spawn(move || console.answer(&sent)).join().is_err());
    assert_eq!(outcome(&bench, &browser, &identifier(&asked))["state"], "refused");
}

#[test]
fn adm_1_7_an_order_is_remembered_for_as_long_as_its_session_and_needs_an_identifier() {
    let bench = Bench::new();
    let browser = bench.administrator();
    let first = browser.asks("POST", "/api/1/backups");
    assert_eq!(bench.console.answer(&first).status, 202);
    // The session is used until its last minute, and its first order is still known.
    for _ in 0..19 {
        bench.clock.advance(MINUTE * 25);
        assert_eq!(outcome(&bench, &browser, &identifier(&first))["state"], "accepted");
    }
    bench.clock.advance(MINUTE * 5);
    // With the session goes its order: the same identifier is of nobody then.
    let another = bench.administrator();
    let mut again = another.asks("POST", "/api/1/backups");
    set(&mut again, "ornis-order", &identifier(&first));
    assert_eq!(bench.console.answer(&again).status, 202);
    let bench = Bench::new();
    let browser = bench.administrator();
    for wrong in ["", "1", &"A".repeat(32), &"0".repeat(33)] {
        let mut asked = browser.asks("POST", "/api/1/backups");
        set(&mut asked, "ornis-order", wrong);
        assert_eq!(bench.console.answer(&asked).status, 400, "{wrong}");
    }
    assert_eq!(bench.done(), Vec::<String>::new());
}

/// Give the order of a registration link, and go to the sign-in that confirms it.
fn ordered(bench: &Bench, browser: &mut Browser) -> (String, Answer) {
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned(), "openToDevices".to_owned()];
    let asked = browser.asks("POST", LINK);
    let answer = bench.console.answer(&asked);
    assert_eq!(
        (answer.status, code(&answer).as_str()),
        (403, "ORN_ACS_CONFIRMATION_REQUIRED")
    );
    // A person takes some seconds to sign in again.
    bench.clock.advance(Duration::from_secs(5));
    let begun = bench.console.answer(&browser.asks("GET", "/confirmation"));
    browser.take(&begun);
    (identifier(&asked), begun)
}

fn take(bench: &Bench, browser: &Browser) -> Answer {
    bench.console.answer(&browser.asks("POST", "/api/1/confirmed"))
}

#[test]
fn adm_1_8_cases_18_and_18b_a_confirmed_order_is_carried_out_once_and_its_link_given_once() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let (order, begun) = ordered(&bench, &mut browser);
    assert_eq!(bench.done(), Vec::<String>::new());
    // The session of the provider ends before the new sign-in (ACS-3.5).
    assert_eq!(bench.program.state().ended, [Some("sid-of-elena".to_owned())]);
    bench.knows("fresh", person("elena", &[Administrator]));
    let returned = bench.returns(&browser, &begun, "fresh");
    let page = bench.console.answer(&returned);
    let text = String::from_utf8(page.body().to_vec()).expect("text");
    assert!(
        text.contains("url=/people/lucia/invitation\"") && !text.contains("one-time-secret"),
        "{text}"
    );
    assert_eq!(bench.done(), ["giveRegistrationLink"]);
    // Its return opened twice.
    assert_eq!(bench.console.answer(&returned).status, 400);
    assert_eq!(bench.done(), ["giveRegistrationLink"]);
    // What is kept of it says that it was given, never what it held.
    let known = outcome(&bench, &browser, &order);
    assert_eq!(known, json!({ "state": "accepted", "task": null, "problem": null }));
    assert_eq!(bench.session(&browser)["confirmed"], true);
    let another = bench.enter(person("tomas", &[Administrator]));
    assert_eq!(take(&bench, &another).status, 404);
    let given = body(&take(&bench, &browser));
    assert_eq!(
        (given["operation"].as_str(), given["state"].as_str()),
        (Some("giveRegistrationLink"), Some("done"))
    );
    assert!(
        given["link"]["link"]
            .as_str()
            .is_some_and(|link| link.ends_with("#one-time-secret"))
    );
    assert_eq!(
        (
            take(&bench, &browser).status,
            bench.session(&browser)["confirmed"].as_bool()
        ),
        (404, Some(false))
    );
}

#[test]
fn adm_1_8_case_18b_an_answer_that_nobody_takes_is_gone_after_5_minutes() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let (_, begun) = ordered(&bench, &mut browser);
    bench.knows("fresh", person("elena", &[Administrator]));
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &begun, "fresh")).status,
        200
    );
    bench.clock.advance(MINUTE * 5);
    assert_eq!(take(&bench, &browser).status, 404);
}

#[test]
fn adm_1_8_case_18_another_person_an_earlier_sign_in_and_a_lost_role_confirm_nothing() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let refusals: [(&str, &dyn Fn(), &str); 4] = [
        (
            "another",
            &|| bench.knows("fresh", person("tomas", &[Administrator])),
            "ORN_ACS_CONFIRMATION_REQUIRED",
        ),
        (
            "cancelled",
            &|| drop(bench.program.state().codes.remove("fresh")),
            "ORN_ACS_CONFIRMATION_REQUIRED",
        ),
        (
            "earlier",
            &|| {
                bench.knows("fresh", person("elena", &[Administrator]));
                let mut state = bench.program.state();
                let sign_in = state.codes.get_mut("fresh").and_then(Option::as_mut).expect("known");
                sign_in.1.instant = Some(bench.now() - Duration::from_secs(7));
            },
            "ORN_ACS_CONFIRMATION_REQUIRED",
        ),
        (
            "lowered",
            &|| {
                bench.knows("fresh", person("elena", &[Administrator]));
                bench
                    .program
                    .state()
                    .roles
                    .insert("elena".to_owned(), Some(vec![Reader]));
            },
            "",
        ),
    ];
    for (name, prepare, expected) in refusals {
        let (order, begun) = ordered(&bench, &mut browser);
        prepare();
        assert_eq!(
            bench.console.answer(&bench.returns(&browser, &begun, "fresh")).status,
            200,
            "{name}"
        );
        let known = outcome(&bench, &browser, &order);
        let given = body(&take(&bench, &browser));
        for problem in [&known["problem"], &given["problem"]] {
            assert_eq!(problem["code"].as_str().unwrap_or_default(), expected, "{name}");
        }
        assert_eq!(
            (known["state"].as_str(), given["link"].is_null()),
            (Some("refused"), true),
            "{name}"
        );
    }
    assert_eq!(bench.done(), Vec::<String>::new());
}

#[test]
fn adm_1_8_case_18_after_5_minutes_or_with_the_state_of_another_order_nothing_is_done() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let (_, late) = ordered(&bench, &mut browser);
    bench.clock.advance(MINUTE * 5);
    bench.knows("fresh", person("elena", &[Administrator]));
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &late, "fresh")).status,
        400
    );
    // A second order takes the place of the first one, whose return is no longer good.
    let (_, first) = ordered(&bench, &mut browser);
    let tied = browser.clone();
    assert_eq!(
        bench
            .console
            .answer(&browser.asks("POST", "/api/1/address/devices"))
            .status,
        403
    );
    bench.knows("fresh", person("elena", &[Administrator]));
    assert_eq!(bench.console.answer(&bench.returns(&tied, &first, "fresh")).status, 400);
    assert_eq!(bench.done(), Vec::<String>::new());
    let second = bench.console.answer(&browser.asks("GET", "/confirmation"));
    browser.take(&second);
    let page = bench.console.answer(&bench.returns(&browser, &second, "fresh"));
    let text = String::from_utf8(page.body().to_vec()).expect("text");
    assert!(text.contains(&format!("url=/tasks/{TASK}\"")), "{text}");
    assert_eq!(
        (bench.done(), take(&bench, &browser).status),
        (vec!["openToDevices".to_owned()], 404)
    );
    // Nothing waits: the first screen.
    assert_eq!(
        bench
            .console
            .answer(&browser.asks("GET", "/confirmation"))
            .header("location"),
        Some("/")
    );
}

#[test]
fn adm_1_8_an_order_that_answers_a_link_at_once_is_not_given_again() {
    let bench = Bench::with(|_, _| {
        Ok(Given {
            body: Some(json!({ "link": "one-time-secret" })),
            once: Some("link"),
            ..Given::default()
        })
    });
    let browser = bench.administrator();
    let asked = support::with_body(browser.asks("POST", "/api/1/people"), &json!({ "name": "Lucía" }));
    assert_eq!(bench.console.answer(&asked).status, 201);
    let again = bench.console.answer(&asked);
    assert_eq!((again.status, body(&again)["code"].is_null()), (404, true));
    assert_eq!(bench.done().len(), 1);
}

#[test]
fn adm_1_4_a_console_without_its_program_answers_that_it_cannot() {
    let bench = Bench::new();
    let browser = bench.administrator();
    bench.console.put(None);
    assert_eq!(
        bench.console.answer(&browser.asks("GET", "/api/1/installation")).status,
        500
    );
    assert_eq!(bench.console.answer(&request("GET", "/sign-in")).status, 500);
    let program = bench.program.clone();
    bench.console.put(Some(Arc::new(program)));
    assert_eq!(bench.session(&browser)["name"], "Name of elena");
}
