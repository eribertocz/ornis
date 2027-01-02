//! What a return from the provider and an order find when there is no place for them now (ADM-1.4, ADM-1.8, ADM-7.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole::{Administrator, Reader};
use ornis_console::{Answer, Asked, Refusal};
use serde_json::{Value, json};
use std::sync::mpsc::channel;
use std::time::Duration;
use support::{Bench, Browser, TASK, body, code, person, set, task};

const LINK: &str = "/api/1/people/lucia/registration";
const IN_PROGRESS: &str = "__Host-ornis-sign-in";

/// `asked`, from the device `device`.
fn from(mut asked: Asked, device: u8) -> Asked {
    asked.from = Some([192, 0, 2, device].into());
    asked
}

/// The return of a new sign-in of `name`, that nobody sent yet.
fn return_of(bench: &Bench, name: &str) -> Asked {
    bench.knows(name, person(name, &[Reader]));
    let mut browser = Browser::default();
    let begun = bench.console.answer(&from(browser.asks("GET", "/sign-in"), 200));
    browser.take(&begun);
    bench.returns(&browser, &begun, name)
}

fn ends_the_sign_in(answer: &Answer) -> bool {
    let mut cookies = answer.headers.iter().filter(|(name, _)| *name == "set-cookie");
    cookies.any(|(_, value)| value.starts_with(IN_PROGRESS))
}

/// Several persons behind one router: those that find no place wait for one, and whoever does not get it keeps its sign-in.
#[test]
fn adm_1_4_a_return_without_a_place_waits_for_one_and_then_leaves_its_sign_in_as_it_was() {
    let bench = Bench::new();
    let names = ["a", "b", "c", "d", "e", "f", "g"];
    let returns: Vec<Asked> = names.iter().map(|name| from(return_of(&bench, name), 1)).collect();
    let slow = bench.program.state().slow.clone();
    let waits = slow.write().expect("no panic");
    let (tell, told) = channel();
    std::thread::scope(|scope| {
        for (place, asked) in returns.iter().enumerate() {
            let (tell, bench) = (tell.clone(), &bench);
            scope.spawn(move || {
                tell.send((place, bench.console.answer(asked)))
                    .expect("the test listens")
            });
        }
        // Two have a place and four wait: the other one hears it at once.
        let (without, answer) = told.recv().expect("an answer");
        assert_eq!((answer.status, ends_the_sign_in(&answer)), (500, false));
        drop(waits);
        for (_, answer) in told.iter().take(6) {
            assert_eq!((answer.status, ends_the_sign_in(&answer)), (200, true));
        }
        // The same return, once more: it is as good as it was.
        assert_eq!(bench.console.answer(&returns[without]).status, 200);
        assert_eq!(
            bench.console.answer(&returns[without]).status,
            400,
            "and good for one use"
        );
    });
    assert_eq!(bench.program.state().finished, 7);
}

/// The page of a return that was used, whose only way is to the console: nobody signs in again, and no cookie changes.
fn goes_on(answer: &Answer) {
    let page = String::from_utf8(answer.body().to_vec()).expect("text");
    assert!(page.contains(r#"href="/""#) && page.contains(">Continue<"), "{page}");
    assert!(!page.contains("/sign-in") && !page.contains("<h1>"), "{page}");
    assert!(answer.headers.iter().all(|(name, _)| *name != "set-cookie"));
    assert_eq!(answer.status, 400);
}

/// The page that says what happened and offers to sign in again.
fn offers_again(answer: &Answer) {
    let page = String::from_utf8(answer.body().to_vec()).expect("text");
    assert!(page.contains("<h1>") && page.contains(r#"href="/sign-in""#), "{page}");
    assert!(!page.contains("http-equiv"), "it goes nowhere by itself: {page}");
    assert_eq!((answer.status, ends_the_sign_in(answer)), (400, false));
}

/// Load `returned` twice at once while the provider does not answer: the first answer, which waits for nobody, and then the other.
fn load_twice(bench: &Bench, returned: &Asked, first: impl FnOnce(&Answer)) -> Answer {
    let slow = bench.program.state().slow.clone();
    let waits = slow.write().expect("no panic");
    let (tell, told) = channel();
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let tell = tell.clone();
            scope.spawn(move || tell.send(bench.console.answer(returned)).expect("the test listens"));
        }
        first(&told.recv_timeout(Duration::from_secs(20)).expect("an answer"));
        drop(waits);
        told.recv().expect("an answer")
    })
}

/// A browser that gives up a slow load and begins it again: one of them opens the session, and the other one never waits for it.
#[test]
fn adm_1_4_a_return_that_is_loaded_twice_leaves_nobody_waiting() {
    let bench = Bench::new();
    bench.knows("x", person("elena", &[Reader]));
    let mut browser = Browser::default();
    let begun = bench.console.answer(&browser.asks("GET", "/sign-in"));
    browser.take(&begun);
    let returned = bench.returns(&browser, &begun, "x");
    // No session is open yet.
    let opened = load_twice(&bench, &returned, offers_again);
    assert_eq!(opened.status, 200);
    assert_eq!(bench.program.state().finished, 1);
    browser.take(&opened);
    // Once more, while its session lasts and after it.
    goes_on(&bench.console.answer(&returned));
    browser.token = bench.session(&browser)["token"].as_str().expect("a token").to_owned();
    assert_eq!(
        bench.console.answer(&browser.asks("DELETE", "/api/1/session")).status,
        204
    );
    offers_again(&bench.console.answer(&returned));
}

/// The answer of a confirmed order is given once to its session: the page that is loaded again never offers to end that one.
#[test]
fn adm_1_8_case_15n_the_return_of_a_confirmation_that_is_loaded_twice_keeps_the_session_and_its_answer() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let returned = confirms(&bench, &mut browser);
    // The order is not done yet.
    let confirmed = load_twice(&bench, &returned, goes_on);
    assert_eq!(confirmed.status, 200);
    goes_on(&bench.console.answer(&returned));
    assert_eq!((bench.done().len(), bench.program.state().finished), (1, 2));
    assert_eq!(bench.session(&browser)["confirmed"], json!(true));
    // A state that nobody knows says nothing of it, and another browser has nothing of this one.
    let mut other = returned.clone();
    other.query = "code=x&state=another".to_owned();
    offers_again(&bench.console.answer(&other));
    bench.clock.advance(Duration::from_secs(9 * 60 * 60));
    offers_again(&bench.console.answer(&returned));
}

/// An administrator with an order that waits, in the page of its provider.
fn confirms(bench: &Bench, browser: &mut Browser) -> Asked {
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned()];
    bench.clock.advance(Duration::from_secs(5));
    assert_eq!(
        code(&bench.console.answer(&browser.asks("POST", LINK))),
        "ORN_ACS_CONFIRMATION_REQUIRED"
    );
    let begun = bench.console.answer(&browser.asks("GET", "/confirmation"));
    browser.take(&begun);
    bench.knows("fresh", person("elena", &[Administrator]));
    bench.returns(browser, &begun, "fresh")
}

#[test]
fn adm_1_8_a_confirmation_has_places_of_its_own_and_without_one_its_order_still_waits() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    let returned = from(confirms(&bench, &mut browser), 1);
    let slow = bench.program.state().slow.clone();
    let waits = slow.write().expect("no panic");
    let (tell, told) = channel();
    std::thread::scope(|scope| {
        // The same device fills its places of the sign-ins, and then the session those of its own.
        for asked in [
            Browser::default().asks("GET", "/sign-in"),
            Browser::default().asks("GET", "/sign-in"),
            Browser::default().asks("GET", "/sign-in"),
        ] {
            let (tell, bench) = (tell.clone(), &bench);
            scope.spawn(move || {
                tell.send(bench.console.answer(&from(asked, 1)).status)
                    .expect("the test listens")
            });
        }
        assert_eq!(told.recv().expect("an answer"), 500, "the third sign-in has none");
        for _ in 0..3 {
            let (tell, bench, browser) = (tell.clone(), &bench, &browser);
            scope.spawn(move || {
                let asked = from(browser.asks("GET", "/confirmation"), 1);
                tell.send(bench.console.answer(&asked).status)
                    .expect("the test listens")
            });
        }
        assert_eq!(told.recv().expect("an answer"), 500, "nor the third confirmation");
        drop(waits);
        assert_eq!(told.iter().take(4).collect::<Vec<u16>>(), [303; 4]);
    });
    assert_eq!(bench.done(), Vec::<String>::new());
    assert_eq!(bench.console.answer(&returned).status, 200);
    assert_eq!(bench.done(), ["giveRegistrationLink"]);
}

/// A restore goes on: a change is busy, and says with what, before anybody is asked about the role.
#[test]
fn adm_7_1_an_order_during_a_task_that_nothing_may_follow_is_busy_and_names_it() {
    let bench = Bench::new();
    bench.program.state().tasks.insert(TASK.to_owned(), task("running"));
    let mut browser = bench.administrator();
    let accepted = browser.asks("POST", "/api/1/backups");
    assert_eq!(bench.console.answer(&accepted).status, 202);
    let returned = confirms(&bench, &mut browser);
    let runs = json!({ "task": TASK, "kind": "restore", "expected_end": null, "zone": "America/Bogota" });
    bench.program.state().busy = Some(Refusal::busy(Some(runs.clone())));
    let looks = bench.program.state().looks;
    let refused = bench.console.answer(&browser.asks("POST", "/api/1/backups"));
    assert_eq!(
        (refused.status, &body(&refused)["code"], &body(&refused)["task"]),
        (409, &json!("ORN_ADM_BUSY"), &runs)
    );
    assert_eq!(bench.program.state().looks, looks, "nobody is asked");
    // One that was carried out before says what became of it, and never that nothing changed.
    let again = bench.console.answer(&accepted);
    assert_eq!((again.status, &body(&again)["task"]), (202, &json!(TASK)));
    // Whoever comes back to confirm one finds it as it was, once the task ended.
    let answer = bench.console.answer(&returned);
    assert_eq!((answer.status, ends_the_sign_in(&answer)), (500, false));
    // Reading, choosing the language and leaving are no change of the installation.
    assert_eq!(bench.session(&browser)["name"], "Name of elena");
    bench.program.state().busy = None;
    assert_eq!(bench.console.answer(&returned).status, 200);
    assert_eq!(bench.done().last().map(String::as_str), Some("giveRegistrationLink"));
    let left = |busy: Option<Refusal>| {
        bench.program.state().busy = busy;
        bench.console.answer(&browser.asks("DELETE", "/api/1/session")).status
    };
    assert_eq!(left(Some(Refusal::busy(None))), 204);
}

/// The token that opened the session says no `auth_time`: when it was given is what the first confirmation comes after.
#[test]
fn adm_1_8_the_first_confirmation_is_later_than_a_token_that_says_no_sign_in() {
    let bench = Bench::new();
    bench.program.state().behind = Duration::from_secs(300);
    let issued = bench.now();
    let instant = |code: &str, instant| {
        let mut state = bench.program.state();
        let known = state.codes.get_mut(code).and_then(Option::as_mut).expect("known");
        known.1.instant = instant;
    };
    let answers = |browser: &Browser| -> Value {
        let told = body(&bench.console.answer(&browser.asks("POST", "/api/1/confirmed")));
        told["state"].clone()
    };
    bench.knows("first", person("elena", &[Administrator]));
    instant("first", None);
    bench.program.state().issued = Some(issued);
    let mut browser = Browser::default();
    let begun = bench.console.answer(&browser.asks("GET", "/sign-in"));
    browser.take(&begun);
    let entered = bench.console.answer(&bench.returns(&browser, &begun, "first"));
    browser.take(&entered);
    browser.token = bench.session(&browser)["token"].as_str().expect("a token").to_owned();
    for (at, state) in [
        (issued - Duration::from_secs(1), "refused"),
        (issued, "refused"),
        (issued + Duration::from_secs(1), "done"),
    ] {
        let returned = confirms(&bench, &mut browser);
        instant("fresh", Some(at));
        assert_eq!(bench.console.answer(&returned).status, 200);
        assert_eq!(answers(&browser), state, "{at:?}");
    }
}

/// Whoever leaves has its line, though it works no more once it is written.
#[test]
fn arc_4_1_an_order_that_ends_its_session_has_a_line_of_its_own() {
    let bench = Bench::new();
    let (elena, lucas) = (bench.administrator(), bench.enter(person("lucas", &[Administrator])));
    bench.console.answer(&Browser::default().asks("GET", "/api/1/record"));
    let last = || bench.program.state().lines.last().cloned().expect("a line");
    bench.console.answer(&elena.asks("DELETE", "/api/1/session"));
    assert!(last().ends_with(" signOut 204"), "{}", last());
    // Its role was taken away for good since the last request.
    bench.program.state().roles.insert("lucas".to_owned(), None);
    bench.console.answer(&lucas.asks("POST", "/api/1/backups"));
    assert!(last().ends_with(" startBackup 401"), "{}", last());
}

/// Case 15j: one device asks without a pause, and the others go on.
#[test]
fn adm_1_4_case_15j_who_asks_without_a_pause_stops_nobody() {
    let bench = Bench::new();
    let elena = bench.administrator();
    bench.program.state().lines.clear();
    let has_ended = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        for number in 0..4 {
            let (bench, has_ended) = (&bench, &has_ended);
            scope.spawn(move || {
                let mut own = Browser::default();
                own.take(&bench.console.answer(&from(own.asks("GET", "/sign-in"), 66)));
                while !has_ended.load(std::sync::atomic::Ordering::SeqCst) {
                    bench
                        .console
                        .answer(&from(Browser::default().asks("GET", "/sign-in"), 66));
                    let mut wrong = own.asks("GET", &format!("/signed-in?code=x&state=wrong-{number}"));
                    set(&mut wrong, "sec-fetch-site", "cross-site");
                    assert_eq!(bench.console.answer(&from(wrong, 66)).status, 400);
                }
            });
        }
        for number in 0..50 {
            let name = format!("person-{number}");
            let lucia = bench.enter(person(&name, &[Reader]));
            assert_eq!(bench.session(&lucia)["name"], format!("Name of {name}"));
            assert_eq!(bench.console.answer(&elena.asks("POST", "/api/1/backups")).status, 202);
        }
        has_ended.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let lines = bench.program.state().lines.clone();
    let of_others = lines
        .iter()
        .filter(|line| !line.ends_with(" done") && !line.ends_with(" 202"));
    assert!(of_others.count() <= 1, "one a minute, and the clock stands still");
}
