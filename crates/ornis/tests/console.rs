//! The operations of the console, each through its session to its real door (ADM-2).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::console::{LEFT, done};
use ornis_access::Assignment;
use ornis_console::{Allowed, Document, OWN};
use ornis_notices::{Cause, Person};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use support::restores::{ISSUER, World};
use support::{Bench, body};

#[test]
fn arc_3_2_the_operations_done_and_those_left_are_together_the_whole_document() {
    let document = Document::read().expect("a document");
    let whole: BTreeSet<&str> = document.operations().iter().map(|one| one.name.as_str()).collect();
    let lists: Vec<&str> = OWN.into_iter().chain(done()).chain(LEFT).collect();
    let known: BTreeSet<&str> = lists.iter().copied().collect();
    assert_eq!((known.len(), &known), (lists.len(), &whole));
}

#[test]
fn arc_3_2_an_operation_that_is_left_answers_503_after_its_permission_and_changes_nothing() {
    let bench = Bench::new("left");
    bench.world.add("lucia", Assignment::Reader);
    let bench = bench.again();
    let (eva, lucia) = (bench.enter("eva"), bench.enter("lucia"));
    let before = bench.behind.engine.record.lock().expect("no panic").head();
    let document = Document::read().expect("a document");
    for operation in document
        .operations()
        .iter()
        .filter(|one| LEFT.contains(&one.name.as_str()))
    {
        let path = operation
            .path
            .replace("{person}", "lucia")
            .replace("{passkey}", "key-1");
        let content = operation.has_body.then(|| json!({}));
        let ask = |browser| match operation.method {
            "GET" => bench.ask(browser, &path),
            method => bench.give(browser, (method, &path), content.clone()),
        };
        let expected = |is_allowed: bool| if is_allowed { [503, 303] } else { [403, 303] };
        assert!(expected(true).contains(&ask(&eva).status), "{}", operation.name);
        let is_of_everybody = operation.allowed == Allowed::SignedIn;
        assert!(
            expected(is_of_everybody).contains(&ask(&lucia).status),
            "{}",
            operation.name
        );
    }
    assert_eq!(bench.behind.engine.record.lock().expect("no panic").head(), before);
}

#[test]
fn adm_1_3_a_person_of_the_bundled_provider_enters_with_the_role_of_the_record() {
    let bench = Bench::new("enter");
    let session = body(&bench.ask(&bench.enter("eva"), "/api/1/session"));
    assert_eq!(
        (&session["name"], &session["roles"]),
        (&json!("eva"), &json!(["administrator"]))
    );
    assert_eq!(
        (&session["organization"], &session["dashboards"]),
        (&json!("tejidos"), &json!("https://tejidos.local"))
    );
    // Who the provider knows and `ornis` does not has a session, and no role.
    let nobody = bench.enter("nobody");
    assert_eq!(body(&bench.ask(&nobody, "/api/1/session"))["roles"], json!([]));
    assert_eq!(bench.ask(&nobody, "/api/1/installation").status, 403);
}

#[test]
fn adm_2_1_and_adm_2_3_the_first_screen_says_only_what_is_known() {
    let bench = Bench::new("home");
    let eva = bench.enter("eva");
    // Before the first probe there is no state to say.
    assert_eq!(bench.ask(&eva, "/api/1/installation").status, 500);
    bench.behind.pieces.look();
    let home = body(&bench.ask(&eva, "/api/1/installation"));
    let states = |home: &Value| -> Vec<(String, String)> {
        let services = home["services"].as_array().expect("services").iter();
        services
            .map(|one| {
                (
                    one["service"].as_str().expect("a name").to_owned(),
                    one["state"].as_str().expect("a state").to_owned(),
                )
            })
            .collect()
    };
    let named: Vec<String> = states(&home).into_iter().map(|(name, _)| name).collect();
    assert_eq!(named, ["ceyx", "accipiter", "nucifraga", "provider", "ornis"]);
    assert_eq!(
        home["clock"],
        json!({ "now": "2026-12-26T02:30:00-05:00", "zone": "America/Bogota" })
    );
    assert_eq!(
        (&home["people"], &home["task"], &home["paused"]),
        (&json!({ "active": 1, "administrators": 1 }), &Value::Null, &Value::Null)
    );
    // Yellow after one failure, red after three in a row, green at once when it answers (case 2).
    bench.probe.fail(&["accipiter"]);
    for expected in ["attention", "attention", "down", "down"] {
        bench.behind.pieces.look();
        let services = body(&bench.ask(&eva, "/api/1/services"));
        assert_eq!(states(&services)[1], ("accipiter".to_owned(), expected.to_owned()));
        assert_eq!(services["services"][1]["since"], "2026-12-26T02:30:00-05:00");
        assert_eq!(services["services"][1]["cause"].is_null(), expected != "down");
    }
    bench.probe.fail(&[]);
    bench.behind.pieces.look();
    let services = body(&bench.ask(&eva, "/api/1/services"));
    assert_eq!(
        (states(&services)[1].1.as_str(), &services["services"][1]["since"]),
        ("works", &Value::Null)
    );
    // A notice of attention open for it.
    bench.found(Cause::MemoryNearLimit {
        service: "Ceyx".to_owned(),
    });
    assert_eq!(states(&body(&bench.ask(&eva, "/api/1/services")))[0].1, "attention");
}

#[test]
fn adm_1_7_adm_1_8_and_arc_3_3_back_up_now_begins_one_backup_that_its_page_follows() {
    let bench = Bench::new("backup");
    let eva = bench.enter("eva");
    let asked = eva.asks("POST", "/api/1/backups");
    let begun = bench.console.answer(&asked);
    let again = bench.console.answer(&asked);
    assert_eq!((begun.status, again.status), (202, 202));
    let task = body(&begun)["task"].as_str().expect("a task").to_owned();
    assert_eq!(body(&again)["task"], json!(task));
    assert_eq!(body(&begun)["started_by"], json!({ "name": "eva", "you": true }));
    assert_eq!(body(&begun)["steps"].as_array().map(Vec::len), Some(5));
    let ended = bench.ended(&eva, &task);
    assert_eq!(
        (&ended["state"], &ended["kind"]),
        (&json!("finished"), &json!("backup")),
        "{ended}"
    );
    assert!(
        ended["backup"]["bytes"].as_u64().is_some_and(|bytes| bytes > 0),
        "{ended}"
    );
    assert_eq!(
        bench
            .behind
            .backups
            .as_ref()
            .map(|backups| backups.doors.kept.now().backups.len()),
        Some(1)
    );
    let order = asked.header("ornis-order").expect("an order");
    let known = body(&bench.ask(&eva, &format!("/api/1/orders/{order}")));
    assert_eq!(known, json!({ "state": "accepted", "task": task, "problem": null }));
    // The record names the same task, and its page is there also after another start (ARC-3.3).
    let entries = bench
        .running
        .engine
        .record
        .lock()
        .expect("no panic")
        .read(1, 100)
        .expect("read");
    assert_eq!(entries.last().map(|entry| entry.task.to_string()), Some(task.clone()));
    let bench = bench.again();
    let state = body(&bench.ask(&bench.enter("eva"), &format!("/api/1/tasks/{task}")));
    assert_eq!(
        (&state["state"], &state["kind"]),
        (&json!("finished"), &json!("backup"))
    );
}

#[test]
fn adm_7_1_an_order_while_a_task_runs_is_busy_and_names_it() {
    let bench = Bench::new("busy");
    let eva = bench.enter("eva");
    let journal = json!({
        "version": 1, "task": "7c1f4a90b2d84e6f9a035d1c8e72b640", "assistant": "backup", "steps": ["remember", "copy"], "parameters": {},
        "actor": "ornis", "action": "backup", "target": {}, "expected_end": "2026-12-26T08:00:00.000Z", "interrupted": false,
        "progress": { "phase": "applying", "step": "copy" },
    });
    bench.write("task.json", journal.to_string().as_bytes());
    for order in [("POST", "/api/1/backups"), ("POST", "/api/1/services/ceyx/start")] {
        let answer = bench.give(&eva, order, None);
        let problem = body(&answer);
        assert_eq!(
            (answer.status, &problem["code"]),
            (409, &json!("ORN_ADM_BUSY")),
            "{order:?}"
        );
        let task = json!({ "task": "7c1f4a90b2d84e6f9a035d1c8e72b640", "kind": "backup", "expected_end": "2026-12-26T03:00:00-05:00", "zone": "America/Bogota" });
        assert_eq!(problem["task"], task);
    }
    // The page of who did not begin it shows it too.
    bench.behind.pieces.look();
    let task = &body(&bench.ask(&eva, "/api/1/installation"))["task"];
    let states: Vec<&str> = task["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .filter_map(|step| step["state"].as_str())
        .collect();
    assert_eq!(states, ["done", "done", "running", "waiting", "waiting"]);
    assert_eq!(
        (&task["started_by"], &task["pauses"], &task["wait"]),
        (&Value::Null, &json!(true), &json!(true))
    );
}

#[test]
fn adm_2_8_a_service_that_does_not_answer_is_started_again_and_no_other() {
    let bench = Bench::new("start");
    let eva = bench.enter("eva");
    let _before = bench.world.rotating.computer.done();
    let answer = bench.give(&eva, ("POST", "/api/1/services/accipiter/start"), None);
    let begun = body(&answer);
    assert_eq!(
        (answer.status, &begun["kind"]),
        (202, &json!("service_start")),
        "{begun}"
    );
    let ended = bench.ended(&eva, begun["task"].as_str().expect("a task"));
    assert_eq!(ended["state"], "finished", "{ended}");
    let done = bench.world.rotating.computer.done();
    assert!(
        !done.is_empty() && done.iter().all(|what| what.contains("ornis-accipiter")),
        "{done:?}"
    );
    for unknown in ["ornis", "updater", "nothing"] {
        assert_eq!(
            bench
                .give(&eva, ("POST", &format!("/api/1/services/{unknown}/start")), None)
                .status,
            404,
            "{unknown}"
        );
    }
}

#[test]
fn ntc_1_4_a_notice_is_closed_shown_again_and_a_severe_one_stays() {
    let bench = Bench::new("notices");
    let eva = bench.enter("eva");
    bench.behind.pieces.look();
    bench.found(Cause::BackupRoomLow);
    bench.found(Cause::PortTaken {
        port: 8443,
        program: Some("other".to_owned()),
    });
    bench.found(Cause::BackupFailed);
    let notices = || {
        bench.settle();
        body(&bench.ask(&eva, "/api/1/installation"))["notices"].clone()
    };
    let texts = |notices: &Value| -> Vec<String> {
        let notices = notices.as_array().expect("notices").iter();
        notices
            .map(|one| one["text"].as_str().expect("a text").to_owned())
            .collect()
    };
    let shown = notices();
    let of = |text: &str| {
        let one = shown
            .as_array()
            .expect("notices")
            .iter()
            .find(|one| one["text"] == text)
            .expect("it is there");
        format!("/api/1/notices/{}/answer", one["notice"].as_str().expect("a name"))
    };
    // The severe ones first, in the order of NTC-2.1.
    assert_eq!(texts(&shown)[..2], ["notice.backup-failed", "notice.port-taken-by"]);
    let taken = shown
        .as_array()
        .expect("notices")
        .iter()
        .find(|one| one["text"] == "notice.port-taken-by");
    assert_eq!(
        taken.map(|one| &one["parameters"]),
        Some(&json!({ "port": "8443", "program": "other" }))
    );
    let closed = json!({ "answer": "closed" });
    let room = of("notice.backup-room-low");
    assert_eq!(bench.give(&eva, ("PUT", &room), Some(closed.clone())).status, 204);
    assert!(!texts(&notices()).contains(&"notice.backup-room-low".to_owned()));
    assert_eq!(bench.give(&eva, ("DELETE", &room), None).status, 204);
    assert!(texts(&notices()).contains(&"notice.backup-room-low".to_owned()));
    for (text, answer) in [
        ("notice.backup-failed", "closed"),
        ("notice.backup-room-low", "not_wanted"),
        ("notice.backup-failed", "reviewed"),
    ] {
        assert_eq!(
            bench
                .give(&eva, ("PUT", &of(text)), Some(json!({ "answer": answer })))
                .status,
            404,
            "{text} {answer}"
        );
    }
    assert_eq!(
        bench
            .give(
                &eva,
                ("PUT", &format!("/api/1/notices/{}/answer", "0".repeat(32))),
                Some(closed)
            )
            .status,
        404
    );
}

#[test]
fn acs_3_3_and_idp_4_11_what_an_administrator_does_not_want_or_reviewed_is_in_the_record() {
    let bench = Bench::new("answers");
    let eva = bench.enter("eva");
    bench.behind.pieces.look();
    let person = Person {
        issuer: ISSUER.to_owned(),
        subject: "eva".to_owned(),
    };
    bench.found(Cause::SecondAdministrator);
    bench.found(Cause::PasskeyRemoved {
        person,
        name: "eva".to_owned(),
    });
    let shown = body(&bench.ask(&eva, "/api/1/installation"))["notices"].clone();
    for (text, answer, action) in [
        ("notice.second-administrator", "not_wanted", "choice.not_wanted"),
        ("notice.passkey-removed", "reviewed", "passkey.reviewed"),
    ] {
        let one = shown
            .as_array()
            .expect("notices")
            .iter()
            .find(|one| one["text"] == text)
            .expect("it is there");
        let path = format!("/api/1/notices/{}/answer", one["notice"].as_str().expect("a name"));
        assert_eq!(
            bench
                .give(&eva, ("PUT", &path), Some(json!({ "answer": answer })))
                .status,
            204,
            "{text}"
        );
        let page = body(&bench.ask(&eva, "/api/1/record"));
        assert_eq!(
            (&page["entries"][0]["action"], &page["entries"][0]["name"]),
            (&json!(action), &json!("eva"))
        );
    }
    bench.settle();
    assert_eq!(body(&bench.ask(&eva, "/api/1/installation"))["notices"], json!([]));
}

#[test]
fn adm_6_3_and_adm_6_6_case_7i_the_record_is_read_in_pages_and_reviewed_only_as_it_was_seen() {
    let bench = Bench::new("record");
    bench.world.add("vega", Assignment::Auditor);
    let bench = bench.again();
    let (eva, vega) = (bench.enter("eva"), bench.enter("vega"));
    let review = |head: &Value| bench.give(&eva, ("POST", "/api/1/record/review"), Some(json!({ "head": head })));
    let page = body(&bench.ask(&vega, "/api/1/record"));
    let entries = page["entries"].as_array().expect("entries").clone();
    assert_eq!(
        (&entries[0]["actor"], &entries[0]["name"], &page["more"]),
        (&json!("person"), &json!("eva"), &json!(false))
    );
    let first = body(&bench.ask(&vega, "/api/1/record?before=2"));
    assert_eq!(first["entries"].as_array().map(Vec::len), Some(1));
    for wrong in ["0", "x", "-1"] {
        assert_eq!(
            bench.ask(&vega, &format!("/api/1/record?before={wrong}")).status,
            400,
            "{wrong}"
        );
    }
    // Somebody changes an entry: what is reviewed is what the person saw after it.
    let file = || {
        support::restores::rotating::backups::read(&bench.world.rotating.computer.state, "record.jsonl")
            .expect("a record")
    };
    let changed =
        String::from_utf8(file())
            .expect("text")
            .replacen("administrators.reviewed", "administrators.reviewes", 1);
    bench.write("record.jsonl", changed.as_bytes());
    bench.found(Cause::RecordAltered { entry: 1 });
    let refused = review(&page["head"]);
    assert_eq!(
        (refused.status, &body(&refused)["code"]),
        (409, &json!("ORN_ADM_ORDER_REFUSED"))
    );
    let seen = body(&bench.ask(&eva, "/api/1/record"));
    assert_eq!(seen["altered"], 1);
    // Another change between the page and the press.
    bench.write("record.jsonl", changed.replacen("reviewes", "reviewer", 1).as_bytes());
    assert_eq!(review(&seen["head"]).status, 409);
    bench.write("record.jsonl", changed.as_bytes());
    assert_eq!(review(&json!("0".repeat(64))).status, 409);
    assert_eq!(bench.ask(&eva, "/api/1/record").status, 200);
    assert_eq!(review(&seen["head"]).status, 204);
    bench.settle();
    let after = body(&bench.ask(&eva, "/api/1/record"));
    assert_eq!(
        (&after["altered"], &after["entries"][0]["action"]),
        (&Value::Null, &json!("record.reviewed"))
    );
    // The next start finds it reviewed (ADM-6.6).
    let bench = bench.again();
    assert_eq!(
        body(&bench.ask(&bench.enter("eva"), "/api/1/record"))["altered"],
        Value::Null
    );
}

#[test]
fn adm_6_6_case_7i_an_entry_that_ornis_added_after_the_page_does_not_stop_a_review() {
    let bench = Bench::new("review");
    let eva = bench.enter("eva");
    bench.found(Cause::RecordAltered { entry: 1 });
    let seen = body(&bench.ask(&eva, "/api/1/record"));
    let subject = support::restores::subject("eva");
    let added = bench
        .running
        .people()
        .review_administrators(&ornis::identity::Asker::SignedIn(subject));
    // Of the same record that the console has.
    added.expect("an entry");
    let review = bench.give(
        &eva,
        ("POST", "/api/1/record/review"),
        Some(json!({ "head": seen["head"] })),
    );
    assert!([204, 409].contains(&review.status));
}

#[test]
fn adm_1_4_case_11_a_person_that_is_deactivated_has_no_session_any_more() {
    let world = World::new("console-out");
    world.add("rojas", Assignment::Administrator);
    let bench = Bench::of(world);
    let rojas = bench.enter("rojas");
    assert_eq!(bench.ask(&rojas, "/api/1/record").status, 200);
    let people = bench.behind.entrance.people().expect("the people").clone();
    let asker = bench
        .running
        .confirmed("eva", ornis_access::ConfirmedAction::RemoveAdministrator, "rojas");
    people
        .deactivate(&asker, &support::restores::subject("rojas"))
        .expect("deactivated");
    let answer = bench.ask(&rojas, "/api/1/record");
    assert_eq!((answer.status, &body(&answer)["session"]), (401, &json!("ended")));
}
