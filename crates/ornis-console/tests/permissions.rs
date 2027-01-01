//! Every operation of the document with every role and with none (ARC-3.2): the list comes from the document, so a new operation
//! is tried as soon as it is written there.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_access::ProductRole;
use ornis_console::{Allowed, Answer, Document, Form, OWN, Operation};
use serde_json::json;
use support::{Bench, Browser, TASK, code, person, request, task, with_body};

fn address(operation: &Operation) -> String {
    let path = operation
        .path
        .replace("{task}", TASK)
        .replace("{order}", TASK)
        .replace("{notice}", TASK);
    path.replace("{person}", "lucia")
        .replace("{passkey}", "key-1")
        .replace("{service}", "ceyx")
}

fn ask(bench: &Bench, browser: Option<&Browser>, operation: &Operation) -> Answer {
    let asked = browser.map_or_else(
        || request(operation.method, &address(operation)),
        |browser| browser.asks(operation.method, &address(operation)),
    );
    let asked = if operation.has_body {
        with_body(asked, &json!({ "language": "es" }))
    } else {
        asked
    };
    bench.console.answer(&asked)
}

/// Every set of roles that a person may have, none among them.
fn every_set() -> Vec<Vec<ProductRole>> {
    let of = |bits: usize| {
        let roles = ProductRole::ALL.into_iter().enumerate();
        roles
            .filter(|(place, _)| bits >> place & 1 == 1)
            .map(|(_, role)| role)
            .collect()
    };
    (0..1 << ProductRole::ALL.len()).map(of).collect()
}

#[test]
fn arc_3_2_and_adm_1_1_each_operation_answers_only_the_roles_that_the_document_gives_it() {
    let document = Document::read().expect("a document whose operations have a permission");
    let written = include_str!("../openapi.json").matches("\"operationId\"").count();
    assert_eq!(document.operations().len(), written);
    for operation in document.operations() {
        let is_a_refusal = |answer: &Answer| match operation.form {
            Form::Address => answer.header("location") == Some("/"),
            _ => answer.status == 401 || answer.status == 403,
        };
        let bench = Bench::new();
        bench.program.state().tasks.insert(TASK.to_owned(), task("running"));
        if operation.allowed != Allowed::Anyone {
            let answer = ask(&bench, None, operation);
            let is_of_another_origin = operation.is_order() && code(&answer) == "ORN_ADM_ORIGIN_REFUSED";
            assert!(
                is_a_refusal(&answer) && !is_of_another_origin,
                "{} without a session",
                operation.name
            );
        }
        for roles in every_set() {
            let browser = bench.enter(person("somebody", &roles));
            let before = bench.done().len();
            let answer = ask(&bench, Some(&browser), operation);
            let reached = bench.done().len() - before;
            let name = format!("{} with {roles:?}", operation.name);
            let is_allowed = operation.allowed.has(&roles);
            if !is_allowed {
                assert!(is_a_refusal(&answer), "{name}: {}", answer.status);
            } else if operation.form != Form::Address {
                assert!(!is_a_refusal(&answer), "{name}: {}", answer.status);
            }
            // The page of a passkey is asked for only at the return of a fresh sign-in, where the browser goes first (ADM-5.1).
            let is_after_a_sign_in = operation.name == "openOwnPasskey";
            if is_allowed && is_after_a_sign_in {
                assert_ne!(answer.header("location"), Some("/"), "{name}");
            }
            let is_own = is_after_a_sign_in || OWN.contains(&operation.name.as_str());
            assert_eq!(reached, usize::from(is_allowed && !is_own), "{name}");
        }
    }
}

#[test]
fn acs_3_5_each_operation_that_the_document_says_is_confirmed_waits_and_no_other() {
    let document = Document::read().expect("a document");
    for operation in document.operations() {
        if !operation.is_order() || OWN.contains(&operation.name.as_str()) {
            assert!(!operation.confirmation, "{}", operation.name);
            continue;
        }
        let bench = Bench::new();
        // The program asks for a fresh sign-in whatever is ordered: only the document opens that way.
        bench.program.state().confirmed.push(operation.name.clone());
        let browser = bench.administrator();
        let answer = ask(&bench, Some(&browser), operation);
        let waits = answer.status == 403 && code(&answer) == "ORN_ACS_CONFIRMATION_REQUIRED";
        assert_eq!(
            (waits, bench.done().is_empty()),
            (operation.confirmation, operation.confirmation),
            "{}",
            operation.name
        );
    }
}

#[test]
fn adm_2_5_an_address_that_no_operation_has_is_a_page_and_one_of_the_interface_is_absent() {
    let bench = Bench::new();
    for path in ["/", "/record", "/nobody/knows", "/link", "/signed-in/", "/index.html"] {
        let answer = bench.console.answer(&request("GET", path));
        assert_eq!(
            (answer.status, answer.header("content-type")),
            (200, Some("text/html; charset=utf-8")),
            "{path}"
        );
        assert_eq!(answer.header("cache-control"), Some("no-store"), "{path}");
    }
    for path in [
        "/api/1/nothing",
        "/api/2/session",
        "/assets/../index.html",
        "/assets/nothing.js",
        "/api/",
    ] {
        assert_eq!(bench.console.answer(&request("GET", path)).status, 404, "{path}");
    }
    for method in ["POST", "PATCH", "TRACE", "OPTIONS"] {
        assert_eq!(
            bench.console.answer(&request(method, "/api/1/session")).status,
            404,
            "{method}"
        );
    }
    let mut asked = request("GET", "/assets/index-1.js");
    support::set(&mut asked, "accept-encoding", "br, gzip;q=1");
    let answer = bench.console.answer(&asked);
    assert_eq!((answer.status, answer.header("content-encoding")), (200, Some("gzip")));
    assert!(
        answer.body().len() < 4096
            && answer
                .header("cache-control")
                .is_some_and(|kept| kept.contains("immutable"))
    );
}
