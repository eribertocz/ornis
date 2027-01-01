//! What one device, one person or one slow provider cannot take from the others (ADM-1.4, PRC-8.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole::{Administrator, Reader};
use ornis_console::{Given, Refusal};
use serde_json::json;
use std::sync::mpsc::channel;
use std::time::Duration;
use support::{Bench, Browser, TASK, body, code, person, set, task};

const MINUTE: Duration = Duration::from_secs(60);
const LINK: &str = "/api/1/people/lucia/registration";

fn asks_from(device: u8) -> ornis_console::Asked {
    let mut asked = Browser::default().asks("GET", "/sign-in");
    asked.from = Some([192, 0, 2, device].into());
    asked
}

#[test]
fn adm_1_4_one_device_without_a_session_keeps_nobody_out() {
    let bench = Bench::new();
    let slow = bench.program.state().slow.clone();
    let waits = slow.write().expect("no panic");
    let (tell, told) = channel();
    std::thread::scope(|scope| {
        for _ in 0..12 {
            let (tell, bench) = (tell.clone(), &bench);
            scope.spawn(move || {
                tell.send(bench.console.answer(&asks_from(1)).status)
                    .expect("the test listens")
            });
        }
        // It has two places, and no more.
        assert_eq!(told.iter().take(10).collect::<Vec<u16>>(), [500; 10]);
        let (tell, bench) = (tell.clone(), &bench);
        let other = scope.spawn(move || {
            tell.send(bench.console.answer(&asks_from(2)).status)
                .expect("the test listens")
        });
        drop(waits);
        assert_eq!(told.iter().take(3).collect::<Vec<u16>>(), [303; 3]);
        other.join().expect("no panic");
    });
}

/// A return that is refused by itself asks nothing of the provider, and leaves the sign-in that this browser began.
#[test]
fn adm_1_4_a_return_with_another_state_or_without_a_code_asks_nobody() {
    let bench = Bench::new();
    bench.knows("mine", person("elena", &[Administrator]));
    let mut browser = Browser::default();
    let begun = bench.console.answer(&browser.asks("GET", "/sign-in"));
    browser.take(&begun);
    let mut wrong = bench.returns(&browser, &begun, "mine");
    wrong.query = "code=mine&state=another".to_owned();
    assert_eq!(bench.console.answer(&wrong).status, 400);
    assert_eq!(bench.program.state().finished, 0);
    // The person comes back meanwhile, and enters.
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &begun, "mine")).status,
        200
    );
    let begun = bench.console.answer(&browser.asks("GET", "/sign-in"));
    browser.take(&begun);
    let mut cancelled = bench.returns(&browser, &begun, "mine");
    cancelled.query = cancelled.query.replace("code=mine", "error=access_denied");
    assert_eq!(bench.console.answer(&cancelled).status, 400);
    assert_eq!(bench.program.state().finished, 1);
}

#[test]
fn adm_1_4_only_a_page_of_its_own_goes_to_the_provider() {
    let bench = Bench::new();
    for (into, status) in [
        ("image", 400),
        ("iframe", 400),
        ("script", 400),
        ("", 400),
        ("document", 303),
    ] {
        let mut asked = Browser::default().asks("GET", "/sign-in");
        set(&mut asked, "sec-fetch-dest", into);
        assert_eq!(bench.console.answer(&asked).status, status, "{into}");
    }
}

#[test]
fn prc_8_1_who_has_no_session_or_no_role_has_one_line_of_the_log_each_minute() {
    let bench = Bench::new();
    let (elena, nobody) = (bench.administrator(), bench.enter(person("rojas", &[])));
    let lines = |bench: &Bench| bench.program.state().lines.len();
    let before = lines(&bench);
    for _ in 0..500 {
        bench.console.answer(&Browser::default().asks("GET", "/api/1/record"));
        bench
            .console
            .answer(&Browser::default().asks("GET", "/signed-in?state=x&code=y"));
        bench.console.answer(&nobody.asks("GET", "/api/1/record"));
    }
    assert_eq!(lines(&bench), before + 1);
    // Each refusal of somebody who works has its own.
    let mut wrong = elena.asks("POST", "/api/1/backups");
    set(&mut wrong, "origin", "https://evil.example");
    bench.console.answer(&wrong);
    bench.console.answer(&wrong);
    assert_eq!(lines(&bench), before + 3);
    bench.clock.advance(MINUTE);
    bench.console.answer(&nobody.asks("GET", "/api/1/record"));
    let last = bench.program.state().lines.last().cloned().expect("a line");
    assert!(last.ends_with("getRecord 403, and 1499 more before it"), "{last}");
}

#[test]
fn adm_1_10_case_15i_a_person_with_many_sessions_ends_only_its_own() {
    let bench = Bench::new();
    let mut elena = bench.administrator();
    // An order of the administrator waits meanwhile.
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned()];
    bench.clock.advance(Duration::from_secs(5));
    bench.console.answer(&elena.asks("POST", LINK));
    let begun = bench.console.answer(&elena.asks("GET", "/confirmation"));
    elena.take(&begun);
    let first = bench.enter(person("rojas", &[]));
    for _ in 0..15 {
        bench.enter(person("rojas", &[]));
    }
    assert_eq!(bench.session(&first)["name"], "Name of rojas");
    let mut last = first.clone();
    for _ in 0..1100 {
        last = bench.enter(person("rojas", &[]));
    }
    let status = |browser: &Browser| bench.console.answer(&browser.asks("GET", "/api/1/session")).status;
    assert_eq!((status(&first), status(&last), status(&elena)), (401, 200, 200));
    bench.knows("fresh", person("elena", &[Administrator]));
    assert_eq!(
        bench.console.answer(&bench.returns(&elena, &begun, "fresh")).status,
        200
    );
    assert_eq!(bench.done(), ["giveRegistrationLink"]);
}

/// The clock of a company may be five minutes behind this one, and then a sign-in of before the order would look later than it.
#[test]
fn adm_1_8_a_sign_in_that_is_not_later_than_that_of_the_session_confirms_nothing() {
    let bench = Bench::new();
    bench.program.state().behind = MINUTE * 5;
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned()];
    let mut browser = bench.administrator();
    let of_the_session = bench.now();
    let mut confirm = |instant| {
        bench.clock.advance(Duration::from_secs(20));
        assert_eq!(
            code(&bench.console.answer(&browser.asks("POST", LINK))),
            "ORN_ACS_CONFIRMATION_REQUIRED"
        );
        let begun = bench.console.answer(&browser.asks("GET", "/confirmation"));
        browser.take(&begun);
        bench.knows("fresh", person("elena", &[Administrator]));
        let set = |state: &mut ornis_console::Simulated| {
            let known = state.codes.get_mut("fresh").and_then(Option::as_mut).expect("known");
            known.1.instant = Some(instant);
        };
        set(&mut bench.program.state());
        assert_eq!(
            bench.console.answer(&bench.returns(&browser, &begun, "fresh")).status,
            200
        );
        let told = body(&bench.console.answer(&browser.asks("POST", "/api/1/confirmed")));
        told["state"].as_str().expect("a state").to_owned()
    };
    assert_eq!(confirm(of_the_session), "refused");
    assert_eq!(confirm(of_the_session - Duration::from_secs(1)), "refused");
    // One second later it is another sign-in, also when the clock of the provider is behind.
    let later = of_the_session + Duration::from_secs(1);
    assert_eq!(confirm(later), "done");
    // And that one confirms no other order.
    assert_eq!(confirm(later), "refused");
}

#[test]
fn adm_1_8_a_confirmed_order_is_pending_while_it_is_carried_out_and_refused_when_its_work_breaks() {
    let (began, begins) = channel();
    let (go_on, goes_on) = channel::<bool>();
    let (began, goes_on) = (std::sync::Mutex::new(began), std::sync::Mutex::new(goes_on));
    let bench = Bench::with(move |call, _| {
        if call.operation == "giveRegistrationLink" {
            began.lock().expect("no panic").send(()).expect("the test listens");
            let is_right = goes_on.lock().expect("no panic").recv().expect("the test says it");
            assert!(is_right, "the work breaks");
        }
        Ok::<_, Refusal>(Given::default())
    });
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned()];
    for (is_right, expected) in [(true, "accepted"), (false, "refused")] {
        let mut browser = bench.administrator();
        bench.clock.advance(Duration::from_secs(5));
        let asked = browser.asks("POST", LINK);
        bench.console.answer(&asked);
        let begun = bench.console.answer(&browser.asks("GET", "/confirmation"));
        browser.take(&begun);
        bench.knows("fresh", person("elena", &[Administrator]));
        let returned = bench.returns(&browser, &begun, "fresh");
        let order = format!("/api/1/orders/{}", asked.header("ornis-order").expect("an order"));
        let state = |browser: &Browser| body(&bench.console.answer(&browser.asks("GET", &order)))["state"].clone();
        let console = bench.console.clone();
        let work = std::thread::spawn(move || console.answer(&returned).status);
        begins.recv().expect("it began");
        assert_eq!(state(&browser), "pending");
        go_on.send(is_right).expect("it waits");
        assert_eq!(work.join().is_ok(), is_right);
        assert_eq!(state(&browser), expected);
    }
}

#[test]
fn adm_1_4_an_order_repeated_after_its_person_lost_the_role_says_nothing_of_its_task() {
    let bench = Bench::new();
    bench.program.state().tasks.insert(TASK.to_owned(), task("running"));
    let browser = bench.administrator();
    let asked = browser.asks("POST", "/api/1/backups");
    assert_eq!(
        [bench.console.answer(&asked).status, bench.console.answer(&asked).status],
        [202, 202]
    );
    bench
        .program
        .state()
        .roles
        .insert("elena".to_owned(), Some(vec![Reader]));
    let answer = bench.console.answer(&asked);
    assert_eq!((answer.status, body(&answer)["task"].is_null()), (403, true));
}

#[test]
fn adm_2_6_a_person_leaves_also_when_its_role_cannot_be_read() {
    for roles in [None, Some(vec![Administrator])] {
        let bench = Bench::new();
        let mut browser = bench.administrator();
        bench.program.state().is_away = roles.is_some();
        bench.program.state().roles.insert("elena".to_owned(), roles);
        let left = bench.console.answer(&browser.asks("DELETE", "/api/1/session"));
        assert_eq!(left.status, 204);
        browser.take(&left);
        let out = bench.console.answer(&browser.asks("GET", "/sign-out"));
        assert_eq!(out.header("location"), Some("https://id.example/end"));
        assert_eq!(bench.program.state().ended, [Some("sid-of-elena".to_owned())]);
        assert_eq!(
            json!(bench.console.answer(&browser.asks("GET", "/api/1/session")).status),
            401
        );
    }
}
