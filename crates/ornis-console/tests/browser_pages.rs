//! What the browser itself opens (ADM-1.9) and what it keeps (ADM-1.11).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole::{Administrator, Reader};
use ornis_console::Answer;
use serde_json::json;
use std::time::Duration;
use support::{Bench, Browser, body, code, person, set, with_body};

const MINUTE: Duration = Duration::from_secs(60);
const LINK: &str = "/api/1/people/lucia/registration";

fn text(answer: &Answer) -> String {
    String::from_utf8(answer.body().to_vec()).expect("text")
}

/// That `answer` is the page of a sign-in that failed, with nothing of what came.
fn is_the_page(bench: &Bench, answer: &Answer, status: u16, context: &str) {
    let page = text(answer);
    assert_eq!(
        (answer.status, answer.header("content-type")),
        (status, Some("text/html; charset=utf-8")),
        "{context}"
    );
    assert!(
        page.contains("<h1>Ornis no pudo completar el inicio de sesi\u{f3}n</h1>"),
        "{context}: {page}"
    );
    assert!(
        page.contains(r#"<html lang="es">"#)
            && page.contains(r#"href="/sign-in"><span class="words">Entrar de nuevo</span></a>"#)
    );
    assert_eq!(page.matches("<a ").count(), 1, "one link: {page}");
    for never in [
        "<script",
        "http-equiv",
        "<img",
        "evil",
        "state-",
        "access_denied",
        "style",
    ] {
        assert!(!page.contains(never), "{context}: {never} in {page}");
    }
    // The identifier is the one of the line of the log.
    let lines = bench.program.state().lines.clone();
    let line = lines.last().expect("a line");
    assert!(
        page.contains(line.split(' ').next().expect("an identifier")),
        "{context}: {line}"
    );
}

/// Go to `path`, a minute later, with a browser that prefers Spanish.
fn begin(bench: &Bench, browser: &mut Browser, path: &str) -> Answer {
    // Those without a session have one line of the log each minute.
    bench.clock.advance(MINUTE);
    let begun = bench.console.answer(&browser.asks("GET", path));
    browser.take(&begun);
    begun
}

/// The browser comes back to `target`, with the cookie that ties it.
fn comes_back(bench: &Bench, browser: &Browser, begun: &Answer, query: &str) -> Answer {
    let mut asked = bench.returns(browser, begun, "x");
    asked.query = query.replace("{state}", asked.query.rsplit_once("state=").expect("a state").1);
    set(&mut asked, "accept-language", "es-CO,es;q=0.9,en;q=0.8");
    bench.console.answer(&asked)
}

#[test]
fn adm_1_9_case_15c_a_sign_in_that_cannot_go_on_is_a_small_page_that_says_nothing_of_what_came() {
    let bench = Bench::new();
    let hostile = "%3Cscript%3Eevil%3C%2Fscript%3E%3Cimg%20src%3Dx%3E";
    // The provider does not answer: before, and at the return.
    bench.program.state().is_away = true;
    let mut asked = Browser::default().asks("GET", "/sign-in");
    set(&mut asked, "accept-language", "es");
    is_the_page(&bench, &bench.console.answer(&asked), 500, "at the beginning");
    bench.program.state().is_away = false;
    let mut browser = Browser::default();
    let begun = begin(&bench, &mut browser, "/sign-in");
    bench.program.state().is_away = true;
    let answer = comes_back(&bench, &browser, &begun, "code=x&state={state}");
    is_the_page(&bench, &answer, 500, "at the return");
    bench.program.state().is_away = false;
    // "Cancel", with a text of HTML in the address.
    let begun = begin(&bench, &mut browser, "/sign-in");
    let cancelled = format!("error=access_denied&error_description={hostile}&state={{state}}");
    let answer = comes_back(&bench, &browser, &begun, &cancelled);
    is_the_page(&bench, &answer, 400, "cancelled");
    // After 11 minutes.
    let begun = begin(&bench, &mut browser, "/sign-in");
    bench.clock.advance(MINUTE * 11);
    bench.knows("x", person("elena", &[Administrator]));
    let answer = comes_back(&bench, &browser, &begun, "code=x&state={state}");
    is_the_page(&bench, &answer, 400, "late");
    // Without anything of a sign-in.
    bench.clock.advance(MINUTE);
    let answer = comes_back(&bench, &Browser::default(), &begun, hostile);
    is_the_page(&bench, &answer, 400, "of nobody");
    // English is what a browser with another language reads.
    let mut asked = Browser::default().asks("GET", "/signed-in");
    set(&mut asked, "accept-language", "fr");
    assert!(text(&bench.console.answer(&asked)).contains("<h1>Ornis could not complete the sign-in</h1>"));
}

#[test]
fn adm_1_9_case_15c_the_state_of_another_browser_leaves_the_order_that_waits_as_it_was() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned()];
    assert_eq!(
        code(&bench.console.answer(&browser.asks("POST", LINK))),
        "ORN_ACS_CONFIRMATION_REQUIRED"
    );
    let begun = begin(&bench, &mut browser, "/confirmation");
    let answer = comes_back(&bench, &browser, &begun, "code=x&state=state-of-another");
    is_the_page(&bench, &answer, 400, "of another browser");
    assert_eq!(
        (bench.done(), &bench.session(&browser)["confirmed"]),
        (vec![], &json!(false))
    );
    let begun = begin(&bench, &mut browser, "/confirmation");
    bench.knows("fresh", person("elena", &[Administrator]));
    assert_eq!(
        bench.console.answer(&bench.returns(&browser, &begun, "fresh")).status,
        200
    );
    assert_eq!(bench.done(), ["giveRegistrationLink"]);
}

#[test]
fn adm_1_9_case_15d_a_confirmation_cancelled_in_the_provider_goes_back_to_the_page_of_its_order() {
    let bench = Bench::new();
    let mut browser = bench.administrator();
    bench.program.state().confirmed = vec!["giveRegistrationLink".to_owned()];
    bench.console.answer(&browser.asks("POST", LINK));
    let begun = begin(&bench, &mut browser, "/confirmation");
    let page = comes_back(&bench, &browser, &begun, "error=access_denied&state={state}");
    assert!(
        page.status == 200 && text(&page).contains("url=/people/lucia/invitation\""),
        "{}",
        text(&page)
    );
    assert!(text(&page).contains("Continuar"));
    let told = body(&bench.console.answer(&browser.asks("POST", "/api/1/confirmed")));
    assert_eq!(
        (&told["operation"], &told["state"]),
        (&json!("giveRegistrationLink"), &json!("refused"))
    );
    assert_eq!(bench.done(), Vec::<String>::new());
    // The provider that does not answer: it says why, and the order waits still.
    bench.console.answer(&browser.asks("POST", LINK));
    bench.program.state().is_away = true;
    let mut asked = browser.asks("GET", "/confirmation");
    set(&mut asked, "accept-language", "es");
    is_the_page(&bench, &bench.console.answer(&asked), 500, "the confirmation");
    bench.program.state().is_away = false;
    assert_eq!(begin(&bench, &mut browser, "/confirmation").status, 303);
}

#[test]
fn adm_1_11_case_15f_the_language_is_kept_by_the_browser_for_a_year_and_changes_nothing_else() {
    let bench = Bench::new();
    let mut browser = bench.enter(person("lucia", &[Reader]));
    assert_eq!(bench.session(&browser)["language"], "es");
    let asked = with_body(
        browser.asks("PUT", "/api/1/session/language"),
        &json!({ "language": "en" }),
    );
    // The first answer may not arrive: the same order gives the cookie again.
    for _ in 0..2 {
        let answer = bench.console.answer(&asked);
        assert_eq!(
            (answer.status, answer.header("set-cookie")),
            (
                204,
                Some("__Host-ornis-language=en; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=31536000")
            )
        );
        browser.take(&answer);
    }
    assert_eq!(
        (bench.done(), &bench.session(&browser)["language"]),
        (vec![], &json!("en"))
    );
    // Tomorrow, the same browser.
    bench.clock.advance(MINUTE * 60 * 24);
    let chosen: Vec<_> = browser
        .cookies
        .iter()
        .filter(|(name, _)| name == "__Host-ornis-language")
        .cloned()
        .collect();
    let mut tomorrow = bench.enter(person("lucia", &[Reader]));
    assert_eq!(bench.session(&tomorrow)["language"], "es", "another browser");
    tomorrow.cookies.extend(chosen);
    assert_eq!(bench.session(&tomorrow)["language"], "en");
    for wrong in ["fr", "EN", "", "en\"", "en-GB", "%65n"] {
        tomorrow.cookies.retain(|(name, _)| name != "__Host-ornis-language");
        tomorrow
            .cookies
            .push(("__Host-ornis-language".to_owned(), wrong.to_owned()));
        assert_eq!(bench.session(&tomorrow)["language"], "es", "{wrong}");
    }
}

/// Whoever reaches the console may begin a sign-in: those who work do not wait for a provider that is slow.
#[test]
fn adm_1_4_many_sign_ins_at_a_time_with_a_slow_provider_leave_room_for_who_works() {
    let bench = Bench::new();
    let elena = bench.administrator();
    let slow = bench.program.state().slow.clone();
    let waits = slow.write().expect("no panic");
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        for device in 0..32 {
            let (tell, bench) = (tell.clone(), &bench);
            scope.spawn(move || {
                let mut asked = Browser::default().asks("GET", "/sign-in");
                asked.from = Some([192, 0, 2, device].into());
                let answer = bench.console.answer(&asked);
                tell.send(answer.status).expect("the test listens");
            });
        }
        let refused: Vec<u16> = told.iter().take(24).collect();
        assert_eq!(refused, [500; 24]);
        assert_eq!(bench.session(&elena)["name"], "Name of elena");
        drop(waits);
        let begun: Vec<u16> = told.iter().take(8).collect();
        assert_eq!(begun, [303; 8]);
    });
    // Each place is free again after its answer.
    assert_eq!(
        bench.console.answer(&Browser::default().asks("GET", "/sign-in")).status,
        303
    );
}

#[test]
fn eng_1_9_and_adm_1_11_a_console_whose_program_has_not_arrived_says_it_in_the_language_of_who_opens_it() {
    let bench = Bench::new();
    let browser = Browser::default();
    let open = |path: &str, accept: &str, cookie: &str| {
        let mut asked = browser.asks("GET", path);
        set(&mut asked, "accept-language", accept);
        set(&mut asked, "cookie", cookie);
        text(&bench.console.answer(&asked))
    };
    let (spanish, english) = ("Ornis se est\u{e1} abriendo.", "Ornis is opening.");
    for (path, accept, cookie, said, code) in [
        ("/", "es-BO,en;q=0.5", "", spanish, "es"),
        ("/record", "fr", "", english, "en"),
        ("/people/eva", "es", "__Host-ornis-language=en", english, "en"),
        ("/", "en", "__Host-ornis-language=es", spanish, "es"),
        ("/", "es", "__Host-ornis-language=\"><script>", spanish, "es"),
    ] {
        let page = open(path, accept, cookie);
        assert!(
            page.contains(said) && page.contains(&format!("<html lang=\"{code}\">")),
            "{path} {accept} {cookie}: {page}"
        );
        // One way out, to the first page, and nothing of what came.
        assert_eq!(
            (page.matches("<a ").count(), page.matches("href=\"/\"").count()),
            (1, 1),
            "{page}"
        );
        assert!(
            !page.contains("<script")
                && !page.contains("style=")
                && !page.contains(path.trim_start_matches('/').get(..1).map_or("\0", |_| path)),
            "{page}"
        );
    }
}
