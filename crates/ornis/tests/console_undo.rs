//! Who drives a restore of the console, and its undo (BKP-5.5, BKP-5.6, BKP-5.13, ADM-1.4).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restore_orders.rs"]
mod orders;
#[path = "support/console.rs"]
mod support;

use orders::{RESTORE, back_up, check, order, until, without_a_record};
use ornis::restore::NotRestored;
use ornis_durable::{Disk, FileName};
use serde_json::{Value, json};
use std::time::Duration;
use support::restores::World;
use support::{Bench, Browser, body};

#[test]
fn adm_1_4_cases_15l_and_15m_a_session_goes_on_during_a_restore_and_nobody_else_answers_it() {
    let bench = without_a_record("restore-nobody-else");
    let mut eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    let other = bench.enter("eva");
    // An order that was accepted before, and is sent again during the restore.
    let accepted = eva.asks("POST", "/api/1/people/review");
    assert_eq!(bench.console.answer(&accepted).status, 204);
    assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
    let task = bench
        .give_confirmed((&mut eva, "eva"), RESTORE, order(&file.1))
        .expect_err("a task");
    let desk = bench.behind.assistance.restores.clone();
    let bench = bench.restore_meanwhile(|bench| {
        let asks = || desk.restores().and_then(|restores| restores.waits_for()).map(|_| ());
        until("it asks", asks);
        let speak = ("PUT", "/api/1/session/language");
        assert_eq!(bench.give(&other, speak, Some(json!({ "language": "en" }))).status, 204);
        assert_eq!(bench.console.answer(&accepted).status, 204, "its outcome");
        let list = || Some(json!({ "deactivated": [] }));
        let refused = |browser: &Browser| {
            let refused = bench.give(browser, ("POST", "/api/1/restore/people"), list());
            (refused.status, body(&refused)["code"].clone())
        };
        let busy = (409, json!("ORN_ADM_BUSY"));
        assert_eq!(refused(&other), busy, "another session of the same person");
        // Its own session ends: nobody else has the answer, and the services are held.
        assert_eq!(bench.give(&eva, ("DELETE", "/api/1/session"), None).status, 204);
        assert_eq!(refused(&eva).0, 401);
        assert_eq!(refused(&other), busy);
        let seen = bench.read(&other, &format!("/api/1/tasks/{task}"));
        assert_eq!(
            (&seen["state"], &seen["question"]),
            (&json!("running"), &Value::Null),
            "the progress alone"
        );
        assert!(asks().is_some() && !bench.world.rotating.computer.stopped().is_empty());
        // Whoever comes with a new link answers at the door itself.
        let restores = desk.restores().expect("the restores");
        assert_eq!(restores.answer_people(Vec::new()), Some(()));
    });
    assert_eq!(bench.read(&other, &format!("/api/1/tasks/{task}"))["state"], "finished");
    // The list was kept as it is, in the record with the task of the restore.
    let entries = bench.running.entries();
    let of_restore = entries.iter().filter(|entry| entry.task.to_string() == task);
    let actions: Vec<String> = of_restore.map(|entry| entry.action.to_string()).collect();
    assert_eq!(
        actions,
        ["restore", "administrators.reviewed", "restore"],
        "its beginning and its end"
    );
}

/// The second half of case 15m: `ornis` starts again while the restore waits, and whoever signs in then drives nothing.
#[test]
fn adm_1_4_case_15m_a_restore_that_waits_goes_on_waiting_after_ornis_starts_again() {
    let world = World::new("console-restore-starts-again");
    for file in ["record.jsonl", "record-head.json"] {
        let name = FileName::new(file).expect("a name");
        world.rotating.computer.state.remove(&name).expect("removed");
    }
    let running = world.start();
    let backup = running.back_up();
    let waits = running.restore(&backup, world.sheet());
    assert!(matches!(waits, Err(NotRestored::Waits(_))), "{waits:?}");
    drop(running);
    let bench = Bench::of(world);
    let eva = bench.enter("eva");
    let restores = bench.behind.assistance.restores.restores().expect("the restores");
    let again = restores.settle();
    assert!(matches!(again, Err(NotRestored::Waits(_))), "{again:?}");
    bench.meanwhile();
    assert_eq!(bench.ask(&eva, "/api/1/restore").status, 500, "it is of no session");
    let list = Some(json!({ "deactivated": [] }));
    let refused = bench.give(&eva, ("POST", "/api/1/restore/people"), list);
    assert_eq!((refused.status, &body(&refused)["code"]), (409, &json!("ORN_ADM_BUSY")));
    assert!(restores.waits_for().is_some() && !bench.world.rotating.computer.stopped().is_empty());
    // A new link goes on from there.
    restores
        .confirm_people(&restores, Vec::new())
        .expect("asked")
        .expect("restored");
    assert_eq!(bench.world.rotating.computer.stopped(), Vec::<String>::new());
}

const UNDO: (&str, &str) = ("POST", "/api/1/restore/undo");

fn undo(without: Option<&str>) -> Option<Value> {
    Some(json!({ "recovery": null, "check_code": null, "without": without }))
}

/// Restore the backup `file` from the console, as Eva.
fn restore_it(bench: Bench, eva: &mut Browser, file: &(String, String)) -> Bench {
    bench.clock.advance(Duration::from_secs(60));
    assert_eq!(check(&bench, eva, file, None)["state"], "ready");
    let asked = bench.give_confirmed((eva, "eva"), RESTORE, order(&file.1));
    let task = asked.expect_err("a task");
    let bench = bench.restore_meanwhile(|_| {});
    assert_eq!(
        bench.read(eva, &format!("/api/1/tasks/{task}"))["state"],
        "finished",
        "{}",
        bench.world.story()
    );
    bench
}

#[test]
fn bkp_5_5_and_bkp_5_13_an_undo_that_cannot_read_a_part_asks_before_it_goes_without_it() {
    let bench = Bench::new("undo-partial");
    let mut eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    bench.world.write("of the second day");
    let bench = restore_it(bench, &mut eva, &file);
    bench.clock.advance(Duration::from_secs(60));
    let computer = &bench.world.rotating.computer;
    computer.computer().failing.insert("ornis-provider-export".into());
    assert_eq!(bench.give(&eva, UNDO, undo(Some("provider"))).status, 404, "too soon");
    let asked = bench.give_confirmed((&mut eva, "eva"), UNDO, undo(None));
    let task = asked.expect_err("a task");
    let bench = bench.restore_meanwhile(|_| {});
    let ended = bench.read(&eva, &format!("/api/1/tasks/{task}"));
    assert_eq!(
        (&ended["state"], &ended["problem"]["code"]),
        (&json!("failed"), &json!("ORN_BKP_INCOMPLETE")),
        "{ended}"
    );
    assert_eq!(bench.world.written(), "of the first day");
    let restore = bench.read(&eva, "/api/1/restore");
    assert_eq!(restore["unreadable"], "provider", "{restore}");
    assert_ne!(restore["undo"], Value::Null, "it may still be undone");
    assert_eq!(bench.give(&eva, UNDO, undo(Some("ceyx"))).status, 404, "another part");
    bench.clock.advance(Duration::from_secs(60));
    let asked = bench.give_confirmed((&mut eva, "eva"), UNDO, undo(Some("provider")));
    let task = asked.expect_err("a task");
    let bench = bench.restore_meanwhile(|_| {});
    assert_eq!(
        bench.read(&eva, &format!("/api/1/tasks/{task}"))["state"],
        "finished",
        "{}",
        bench.world.story()
    );
    assert_eq!(bench.world.written(), "of the second day");
    let restore = bench.read(&eva, "/api/1/restore");
    assert_eq!(
        (&restore["undo"], &restore["outcome"]["partial"]),
        (&Value::Null, &json!(true)),
        "nothing more is undone: {restore}"
    );
}

#[test]
fn adm_1_8_an_archive_that_is_another_one_after_the_confirmation_is_neither_undone_nor_deleted() {
    let bench = Bench::new("another-archive");
    let mut eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    let backup = bench.world.start().backups.doors.kept.now().backups[0].clone();
    let bench = restore_it(bench, &mut eva, &file);
    for (order, content) in [(UNDO, undo(None)), (("DELETE", "/api/1/restore/archive"), None)] {
        let offered = || bench.read(&eva, "/api/1/restore")["undo"]["file"].clone();
        let before = offered();
        assert_eq!(bench.give(&eva, order, content).status, 403);
        // Meanwhile somebody else restores.
        bench.clock.advance(Duration::from_secs(60));
        let restored = bench.running.restore(&backup, bench.world.sheet());
        assert!(restored.is_ok(), "{restored:?}");
        let after = offered();
        assert_ne!(before, after);
        let confirmed = bench.confirm(&mut eva, "eva").expect("no task");
        assert_eq!(confirmed["state"], "refused", "{confirmed}");
        assert_eq!(bench.read(&eva, "/api/1/restore")["undo"]["file"], after);
    }
}
