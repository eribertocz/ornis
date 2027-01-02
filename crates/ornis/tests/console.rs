//! The operations of the console, each through its session to its real door (ADM-2).
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::console::done;
use ornis_access::Assignment;
use ornis_console::{Allowed, Document, Form, OWN};
use ornis_durable::Disk;
use ornis_notices::Cause;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::time::Duration;
use support::restores::World;
use support::{Bench, body};

#[test]
fn arc_3_2_the_operations_of_the_program_and_of_the_console_are_the_whole_document() {
    let document = Document::read().expect("a document");
    let whole: BTreeSet<&str> = document.operations().iter().map(|one| one.name.as_str()).collect();
    let lists: Vec<&str> = OWN.into_iter().chain(done()).collect();
    let known: BTreeSet<&str> = lists.iter().copied().collect();
    assert_eq!((known.len(), &known), (lists.len(), &whole));
}

#[test]
fn adm_1_1_no_operation_of_an_administrator_answers_a_reader_and_none_is_done() {
    let bench = Bench::new("reader");
    bench.world.add("lucia", Assignment::Reader);
    let bench = bench.again();
    let lucia = bench.enter("lucia");
    let before = bench.behind.engine.record.lock().expect("no panic").head();
    let document = Document::read().expect("a document");
    let own = [Allowed::Anyone, Allowed::SignedIn];
    let all = document.operations().iter().filter(|one| !own.contains(&one.allowed));
    for operation in all {
        let zeros = "0".repeat(32);
        let path = operation.path.replace("{person}", "eva").replace("{passkey}", "key-1");
        let path = path
            .replace("{service}", "ceyx")
            .replace("{task}", &zeros)
            .replace("{notice}", &zeros);
        let content = operation.has_body.then(|| json!({}));
        let answer = match operation.method {
            "GET" => bench.ask(&lucia, &path),
            method => bench.give(&lucia, (method, &path), content),
        };
        // One that the browser itself opens leads back to the console.
        let expected = if operation.form == Form::Address { 303 } else { 403 };
        assert_eq!(answer.status, expected, "{}", operation.name);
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
fn adm_2_8_case_15h_a_service_that_never_answers_fails_and_a_paused_one_is_not_started() {
    let bench = Bench::new("never");
    let eva = bench.enter("eva");
    bench.probe.fail(&["ceyx"]);
    let services = bench.world.rotating.computer.installation.services();
    let ceyx = services
        .iter()
        .find(|service| service.name.to_string().contains("ceyx"))
        .expect("a service");
    bench.world.rotating.computer.manager.fail(&ceyx.name, true);
    let start = ("POST", "/api/1/services/ceyx/start");
    let begun = body(&bench.give(&eva, start, None));
    let ended = bench.ended(&eva, begun["task"].as_str().expect("a task"));
    assert_eq!(
        (&ended["state"], &ended["problem"]["code"]),
        (&json!("failed"), &json!("ORN_PRC_SERVICE_DOWN")),
        "{ended}"
    );
    // It is no entry of the record.
    let entries = bench
        .running
        .engine
        .record
        .lock()
        .expect("no panic")
        .read(1, 100)
        .expect("read");
    assert!(entries.iter().all(|entry| entry.task.to_string() != begun["task"]));
    bench.world.rotating.computer.done();
    let pause = json!({ "version": 1, "since": "2026-12-26T07:00:00.000Z", "services": ["ceyx"] });
    bench.write("pause.json", pause.to_string().as_bytes());
    assert_eq!(bench.give(&eva, start, None).status, 404);
    assert_eq!(bench.world.rotating.computer.done(), Vec::<String>::new());
}

#[test]
fn adm_2_8_a_service_that_does_not_answer_is_started_again_and_no_other() {
    let bench = Bench::new("start");
    let eva = bench.enter("eva");
    bench.probe.fail(&["accipiter"]);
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
    assert_eq!(review.status, 204);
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

/// Cases 15e and 24b: a new start knows no session and no order, and says nothing about them.
#[test]
fn adm_1_10_case_15e_another_start_asks_everybody_to_sign_in_and_knows_no_order_of_before() {
    let bench = Bench::new("restarted");
    let eva = bench.enter("eva");
    bench.probe.fail(&["ceyx"]);
    let asked = eva.asks("POST", "/api/1/services/ceyx/start");
    let begun = body(&bench.console.answer(&asked));
    bench.ended(&eva, begun["task"].as_str().expect("a task"));
    let order = format!("/api/1/orders/{}", asked.header("ornis-order").expect("an order"));
    assert_eq!(body(&bench.ask(&eva, &order))["state"], "accepted");
    let bench = bench.again();
    let answer = bench.ask(&eva, &order);
    assert_eq!((answer.status, &body(&answer)["session"]), (401, &json!("absent")));
    // Another session never hears that nothing changed.
    let state = body(&bench.ask(&bench.enter("eva"), &order));
    assert_eq!(state, json!({ "state": "unknown", "task": null, "problem": null }));
    let task = format!("/api/1/tasks/{}", begun["task"].as_str().expect("a task"));
    assert_eq!(bench.ask(&bench.enter("eva"), &task).status, 404);
}

/// Every line and every file that a day of work leaves, read whole (PRI-6, ENG-1.15).
#[test]
fn eng_1_15_no_secret_is_in_a_line_nor_in_a_file_of_the_state() {
    let bench = Bench::new("secrets");
    let eva = bench.enter("eva");
    let begun = body(&bench.give(&eva, ("POST", "/api/1/backups"), None));
    bench.ended(&eva, begun["task"].as_str().expect("a task"));
    for path in [
        "/api/1/people",
        "/api/1/tasks/1",
        "/signed-in?code=hidden-code&state=hidden-state",
        "/api/1/record",
    ] {
        bench.ask(&eva, path);
    }
    let mut secrets: Vec<String> = eva.cookies.iter().map(|(_, value)| value.clone()).collect();
    secrets.push(eva.token.clone());
    secrets.extend(["code-1", "session-1", "opaque", "hidden-code", "hidden-state"].map(str::to_owned));
    let lines = bench.log.lines();
    assert!(
        lines.iter().any(|line| line.message.contains("signedIn")),
        "the log has the sign-in"
    );
    let mut all: Vec<String> = lines
        .iter()
        .map(|line| format!("{:?} {}", line.task, line.message))
        .collect();
    let state = &bench.world.rotating.computer.state;
    for (name, _) in state.files().expect("the files") {
        let bytes = state.read(&name).expect("read").unwrap_or_default();
        all.push(String::from_utf8_lossy(&bytes).into_owned());
    }
    assert!(all.len() > lines.len() + 3, "the files were read");
    for (secret, text) in secrets
        .iter()
        .flat_map(|secret| all.iter().map(move |text| (secret, text)))
    {
        assert!(!text.contains(secret.as_str()), "{secret} in {text}");
    }
}

/// With the real entrance of a company, whose clock is 2 minutes behind.
#[test]
fn adm_1_8_case_18c_a_company_confirms_with_a_sign_in_that_is_later_than_the_one_that_opened_the_session() {
    let world = World::new("console-company");
    support::configured::of_a_company(&world);
    let bench = Bench::of(world);
    let seconds = || {
        let now = bench.now() - Duration::from_secs(120);
        json!(now.duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs())
    };
    let signs_in_at = |instant: &Value| {
        bench
            .provider
            .known()
            .claims
            .insert("auth_time".to_owned(), instant.clone());
    };
    let first = seconds();
    signs_in_at(&first);
    let mut eva = bench.enter("eva");
    bench.clock.advance(Duration::from_secs(120));
    let order = ("POST", "/api/1/uninstall");
    let refused = bench.give_confirmed((&mut eva, "eva"), order, None).expect("no task");
    assert_eq!(
        (&refused["state"], &refused["problem"]["code"]),
        (&json!("refused"), &json!("ORN_ACS_CONFIRMATION_REQUIRED")),
        "the sign-in that opened the session: {refused}"
    );
    assert_eq!(bench.actions(0).iter().filter(|action| *action == "backup").count(), 0);
    // `confirm` takes two seconds more: the clock of the company goes on with that of `ornis`.
    bench.clock.advance(Duration::from_secs(1));
    signs_in_at(&seconds());
    let task = bench
        .give_confirmed((&mut eva, "eva"), order, None)
        .expect_err("a task");
    assert_eq!(bench.ended(&eva, &task)["state"], "finished");
}
