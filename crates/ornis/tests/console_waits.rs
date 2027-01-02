//! What a person hears of a change is what happened (EXP-3), also when the program is slow, does a task that nothing may follow, or
//! starts again (ARC-3.3).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis_access::Assignment;
use ornis_console::Program;
use ornis_identity::IdentityProvider;
use ornis_notices::Cause;
use serde_json::{Value, json};
use support::{Bench, body};

/// The address of the answer of the first notice whose text is `text`.
fn notice(bench: &Bench, text: &str) -> Option<String> {
    let eva = bench.enter("eva");
    let home = body(&bench.ask(&eva, "/api/1/installation"));
    let notices = home["notices"].as_array().expect("notices").clone();
    let one = notices.into_iter().find(|one| one["text"] == text)?;
    Some(format!(
        "/api/1/notices/{}/answer",
        one["notice"].as_str().expect("a name")
    ))
}

#[test]
fn exp_3_a_choice_that_is_written_is_done_and_one_that_nobody_took_is_never_done_later() {
    let bench = Bench::new("slow-program");
    bench.behind.pieces.look();
    bench.found(Cause::BackupRoomLow);
    let eva = bench.enter("eva");
    let (room, copy) = (
        notice(&bench, "notice.backup-room-low").expect("there"),
        notice(&bench, "notice.outside-copy").expect("there"),
    );
    let press = |path: &str, answer: &str| {
        bench
            .give(&eva, ("PUT", path), Some(json!({ "answer": answer })))
            .status
    };
    // The program does something else for longer than a person waits.
    let (closed, unwanted) = {
        let _busy = bench.state.lock().expect("no panic");
        (press(&room, "closed"), press(&copy, "not_wanted"))
    };
    assert_eq!((closed, unwanted), (500, 204));
    bench.settle();
    assert_eq!(
        notice(&bench, "notice.backup-room-low").as_deref(),
        Some(room.as_str()),
        "nothing changed, as it said"
    );
    assert_eq!(notice(&bench, "notice.outside-copy"), None);
    // On a disk that does not take it nothing changes either.
    bench
        .world
        .rotating
        .computer
        .state
        .fault_at(0, ornis_durable::Fault::Fail);
    let status = press(&room, "closed");
    bench.settle();
    assert_eq!(status == 204, notice(&bench, "notice.backup-room-low").is_none());
}

#[test]
fn ntc_1_4_a_notice_that_was_solved_meanwhile_is_not_brought_back() {
    let bench = Bench::new("solved");
    bench.behind.pieces.look();
    bench.found(Cause::BackupRoomLow);
    let eva = bench.enter("eva");
    let path = notice(&bench, "notice.backup-room-low").expect("there");
    let press = |method: &str, answer: Option<Value>| bench.give(&eva, (method, &path), answer).status;
    assert_eq!(press("PUT", Some(json!({ "answer": "closed" }))), 204);
    assert_eq!(press("DELETE", None), 204);
    assert!(notice(&bench, "notice.backup-room-low").is_some());
    assert_eq!(press("PUT", Some(json!({ "answer": "closed" }))), 204);
    bench
        .state
        .lock()
        .expect("no panic")
        .board
        .solved(&Cause::BackupRoomLow);
    bench.settle();
    assert_eq!(press("DELETE", None), 404);
    assert_eq!(notice(&bench, "notice.backup-room-low"), None);
}

/// A restore or an opening: the sessions go on, and with them the page of the task; everything else waits.
#[test]
fn arc_3_3_the_progress_goes_on_while_nothing_may_follow_the_installation() {
    let bench = Bench::new("meanwhile");
    bench.world.add("lucia", Assignment::Reader);
    let bench = bench.again();
    let eva = bench.enter("eva");
    let asked = eva.asks("POST", "/api/1/backups");
    let begun = body(&bench.console.answer(&asked));
    let task = format!("/api/1/tasks/{}", begun["task"].as_str().expect("a task"));
    let before = bench.ended(&eva, begun["task"].as_str().expect("a task"));
    bench.meanwhile();
    assert_eq!(body(&bench.ask(&eva, &task)), before);
    assert_eq!(body(&bench.ask(&eva, "/api/1/session"))["name"], "eva");
    // Its order says what became of it, and leads there.
    let again = bench.console.answer(&asked);
    assert_eq!(
        (again.status, body(&again)["task"].clone()),
        (202, begun["task"].clone())
    );
    let order = format!("/api/1/orders/{}", asked.header("ornis-order").expect("an order"));
    assert_eq!(body(&bench.ask(&eva, &order))["task"], begun["task"]);
    // The task that goes on, by its journal: nobody invents when it began.
    let journal = json!({
        "version": 1, "task": "7c1f4a90b2d84e6f9a035d1c8e72b640", "assistant": "restore", "steps": ["one"], "parameters": {},
        "actor": "ornis", "action": "restore", "target": {}, "expected_end": "2026-12-26T08:00:00.000Z", "interrupted": false,
        "progress": { "phase": "applying", "step": "one" },
    });
    bench.write("task.json", journal.to_string().as_bytes());
    let seen = body(&bench.ask(&eva, "/api/1/tasks/7c1f4a90b2d84e6f9a035d1c8e72b640"));
    assert_eq!(
        (&seen["state"], &seen["kind"], &seen["started"]),
        (&json!("running"), &json!("restore"), &Value::Null)
    );
    for path in ["/api/1/installation", "/api/1/record", "/api/1/services"] {
        assert_eq!(bench.ask(&eva, path).status, 500, "{path}");
    }
    let refused = bench.give(&eva, ("POST", "/api/1/backups"), None);
    let problem = body(&refused);
    assert_eq!(
        (
            refused.status,
            &problem["code"],
            &problem["task"]["task"],
            &problem["task"]["kind"]
        ),
        (
            409,
            &json!("ORN_ADM_BUSY"),
            &json!("7c1f4a90b2d84e6f9a035d1c8e72b640"),
            &json!("restore")
        )
    );
    assert_eq!(bench.ask(&support::Browser::default(), "/sign-in").status, 500);
}

#[test]
fn arc_3_3_a_task_that_the_console_did_not_begin_does_not_say_when_it_did() {
    let bench = Bench::new("unknown-beginning");
    let eva = bench.enter("eva");
    let entries = bench
        .running
        .engine
        .record
        .lock()
        .expect("no panic")
        .read(1, 100)
        .expect("read");
    let begun = body(&bench.give(&eva, ("POST", "/api/1/backups"), None));
    let task = begun["task"].as_str().expect("a task").to_owned();
    let own = bench.ended(&eva, &task);
    assert_eq!(own["started"], begun["started"]);
    assert!(own["started"].is_string() && !entries.iter().any(|entry| entry.task.to_string() == task));
    let bench = bench.again();
    let of_the_record = body(&bench.ask(&bench.enter("eva"), &format!("/api/1/tasks/{task}")));
    assert_eq!(
        (&of_the_record["started"], of_the_record["ended"].is_string()),
        (&Value::Null, true)
    );
}

/// Case 11: the role of the record is not enough when the provider says another thing at this moment.
#[test]
fn adm_1_4_case_11_an_administrator_whom_the_provider_denies_changes_nothing() {
    let bench = Bench::new("denied");
    let eva = bench.enter("eva");
    assert_eq!(bench.ask(&eva, "/api/1/record").status, 200);
    let subject = support::restores::subject("eva");
    bench.world.rotating.provider.set_active(&subject, false).expect("told");
    let answer = bench.give(&eva, ("POST", "/api/1/backups"), None);
    assert_eq!((answer.status, &body(&answer)["code"]), (403, &Value::Null));
    assert_eq!(
        bench
            .behind
            .backups
            .as_ref()
            .map(|backups| backups.doors.kept.now().backups.len()),
        Some(0)
    );
    // Without an answer nobody knows it.
    bench.world.rotating.provider.set_active(&subject, true).expect("told");
    bench
        .world
        .rotating
        .provider
        .fail_at(0, ornis_identity::ProviderFault::Dead);
    assert_eq!(bench.give(&eva, ("POST", "/api/1/backups"), None).status, 500);
}

/// The sessions, and what is behind them, are of one program: a stop leaves nobody waiting.
#[test]
fn adm_1_4_a_console_with_nothing_behind_it_says_that_it_cannot() {
    let bench = Bench::new("nothing");
    let eva = bench.enter("eva");
    bench.console.put(None);
    assert_eq!(bench.ask(&eva, "/api/1/session").status, 500);
    assert!(bench.reached().facts().organization == "tejidos");
}

/// A review is written in the record before its notice goes: neither a program that is slow nor a cut between both leaves the notice for
/// ever (ADM-6.5).
#[test]
fn adm_6_5_a_record_that_was_reviewed_loses_its_notice_also_when_the_program_was_slow_or_cut() {
    let bench = Bench::new("reviewed-late");
    let altered =
        |bench: &Bench, browser: &support::Browser| body(&bench.ask(browser, "/api/1/record"))["altered"].clone();
    let eva = bench.enter("eva");
    bench.found(Cause::RecordAltered { entry: 1 });
    let head = body(&bench.ask(&eva, "/api/1/record"))["head"].clone();
    let review = Some(json!({ "head": head }));
    {
        let _busy = bench.state.lock().expect("no panic");
        assert_eq!(bench.give(&eva, ("POST", "/api/1/record/review"), review).status, 204);
        assert_eq!(altered(&bench, &eva), json!(1), "the program did not take it yet");
    }
    bench.settle();
    assert_eq!(altered(&bench, &eva), Value::Null);
    // The program was cut between both: the notice is on the disk, and the review in the record.
    let keeps = |bench: &Bench| {
        bench.found(Cause::RecordAltered { entry: 1 });
        let state = bench.state.lock().expect("no panic");
        state.board.keep(state.disk.as_ref()).expect("kept");
    };
    keeps(&bench);
    let bench = bench.again();
    assert_eq!(altered(&bench, &bench.enter("eva")), Value::Null);
    // One that is told after that review waits for another.
    bench.clock.advance(std::time::Duration::from_secs(1));
    keeps(&bench);
    let bench = bench.again();
    assert_eq!(altered(&bench, &bench.enter("eva")), json!(1));
}

/// A restore that begins while an order of before is still being done.
#[test]
fn adm_7_1_an_order_that_goes_on_ends_before_a_restore_begins_and_no_other_one_begins() {
    let bench = Bench::new("in-flight");
    bench.behind.pieces.look();
    bench.settle();
    let eva = bench.enter("eva");
    let copy = notice(&bench, "notice.outside-copy").expect("there");
    let shown = &bench.behind.shown;
    assert!(!shown.has_orders());
    std::thread::scope(|scope| {
        // The program does something else: the order waits for it.
        let busy = bench.state.lock().expect("no panic");
        let order = scope.spawn(|| bench.give(&eva, ("PUT", &copy), Some(json!({ "answer": "not_wanted" }))));
        while !shown.has_orders() {
            std::thread::yield_now();
        }
        shown.take_orders(false);
        let refused = bench.give(&eva, ("POST", "/api/1/backups"), None);
        assert_eq!((refused.status, &body(&refused)["code"]), (409, &json!("ORN_ADM_BUSY")));
        assert_eq!(
            bench.ask(&eva, "/api/1/record").status,
            200,
            "what changes nothing goes on"
        );
        assert!(shown.has_orders(), "it still goes on");
        drop(busy);
        assert_eq!(order.join().expect("no panic").status, 204);
    });
    assert!(!shown.has_orders());
}

/// What begins with one of these words goes on while orders are refused, so none of them may change anything.
#[test]
fn arc_3_2_no_order_of_the_document_has_the_name_of_what_only_reads() {
    let document: Value = serde_json::from_str(include_str!("../../ornis-console/openapi.json")).expect("JSON");
    for operations in document["paths"].as_object().expect("paths").values() {
        let orders = operations.as_object().expect("operations").iter();
        for (method, operation) in orders.filter(|(method, _)| *method != "get") {
            let name = operation["operationId"].as_str().unwrap_or_default();
            assert!(
                !name.starts_with("get") && !name.starts_with("count"),
                "{method} {name}"
            );
        }
    }
}

#[test]
fn adm_7_1_of_many_orders_of_one_instant_only_one_begins() {
    let bench = Bench::new("one-instant");
    let eva = bench.enter("eva");
    let together = std::sync::Barrier::new(8);
    let answers: Vec<(u16, Value)> = std::thread::scope(|scope| {
        let order = || {
            together.wait();
            let answer = bench.give(&eva, ("POST", "/api/1/backups"), None);
            (answer.status, body(&answer)["task"].clone())
        };
        let orders: Vec<_> = (0..8).map(|_| scope.spawn(order)).collect();
        orders
            .into_iter()
            .map(|order| order.join().expect("no panic"))
            .collect()
    });
    let begun: Vec<&Value> = answers
        .iter()
        .filter(|(status, _)| *status == 202)
        .map(|(_, task)| task)
        .collect();
    assert_eq!(begun.len(), 1, "{answers:?}");
    assert!(answers.iter().all(|(status, _)| [202, 409].contains(status)));
    let ended = bench.ended(&eva, begun[0].as_str().expect("a task"));
    assert_eq!(ended["state"], "finished", "{ended}");
}
