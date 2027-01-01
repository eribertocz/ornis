//! The pieces while somebody looks at them, and "Start again" (ADM-2.3, ADM-2.8, ADM-7.1).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::console::{Pieces, Probe};
use ornis_module::Hosted;
use ornis_notices::Board;
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::{Bench, Browser, body};

/// A probe that waits for the test at each service: `accipiter` does not answer.
struct Blocking {
    asked: Mutex<Sender<()>>,
    go_on: Mutex<Receiver<()>>,
}

impl Probe for Blocking {
    fn answers(&self, service: &Hosted) -> bool {
        self.asked.lock().expect("no panic").send(()).expect("the test listens");
        self.go_on.lock().expect("no panic").recv().expect("the test goes on");
        service.held_as.as_deref() != Some("accipiter")
    }
}

#[test]
fn adm_2_1_case_23_a_piece_that_is_down_stays_there_while_the_probes_run() {
    let bench = Bench::new("blocking");
    let ((asked, is_asked), (go_on, goes_on)) = (channel(), channel());
    let probe = Blocking {
        asked: Mutex::new(asked),
        go_on: Mutex::new(goes_on),
    };
    let services = bench.behind.office.services.clone();
    let pieces = Pieces::new(services, Arc::new(probe), Arc::new(bench.clock.clone()));
    let viewer = support::viewer("eva");
    let seen = |pieces: &Pieces| {
        let (_, pieces) = pieces.now(&Board::default(), &viewer, &[]).expect("a look ended");
        let states = pieces
            .iter()
            .map(|piece| (piece.service.clone(), piece.standing.as_str()));
        states.collect::<Vec<_>>()
    };
    let count = pieces.hosted().len();
    let look = |during: &dyn Fn()| {
        let own = pieces.clone();
        let looking = std::thread::spawn(move || own.look());
        for _ in 0..count {
            is_asked.recv().expect("each is asked");
            during();
            go_on.send(()).expect("it waits");
        }
        looking.join().expect("no panic");
    };
    for _ in 0..3 {
        look(&|| {});
    }
    let before = seen(&pieces);
    assert!(before.contains(&("accipiter".to_owned(), "down")) && before.len() == count + 1);
    look(&|| assert_eq!(seen(&pieces), before));
    assert_eq!(seen(&pieces), before);
}

/// Press "Start again" for `service`: the status and what it answers.
fn start(bench: &Bench, browser: &Browser, service: &str) -> (u16, Value) {
    let answer = bench.give(browser, ("POST", &format!("/api/1/services/{service}/start")), None);
    (answer.status, body(&answer))
}

fn hosted(bench: &Bench, module: &str) -> Hosted {
    let found = bench
        .behind
        .pieces
        .hosted()
        .into_iter()
        .find(|(known, _)| known == module);
    found.expect("a service").1
}

#[test]
fn adm_2_8_case_15h_only_a_service_that_does_not_answer_and_that_nobody_holds_is_started() {
    let bench = Bench::new("may-start");
    let eva = bench.enter("eva");
    bench.world.rotating.computer.done();
    assert_eq!(start(&bench, &eva, "accipiter").0, 404, "it works");
    bench.probe.fail(&["accipiter"]);
    let hold = hosted(&bench, "accipiter").hold;
    std::fs::create_dir_all(hold.parent().expect("a folder")).expect("made");
    for (held, status) in [
        (
            r#"{"version":1,"task":"7c1f4a90b2d84e6f9a035d1c8e72b640","services":["accipiter"]}"#,
            404,
        ),
        ("what nobody can read", 404),
    ] {
        std::fs::write(&hold, held).expect("written");
        assert_eq!(start(&bench, &eva, "accipiter").0, status, "{held}");
    }
    assert_eq!(bench.world.rotating.computer.done(), Vec::<String>::new());
    std::fs::write(
        &hold,
        r#"{"version":1,"task":"7c1f4a90b2d84e6f9a035d1c8e72b640","services":["ceyx"]}"#,
    )
    .expect("written");
    assert_eq!(start(&bench, &eva, "accipiter").0, 202);
}

/// It runs and never says that it is ready: the mark of before says nothing. Meanwhile it is the one task (ADM-7.1).
#[test]
fn adm_2_8_and_adm_7_1_a_start_waits_for_a_new_mark_holds_the_lock_and_says_why_it_failed() {
    let bench = Bench::new("old-mark");
    let eva = bench.enter("eva");
    bench.probe.fail(&["ceyx", "accipiter"]);
    let mark = hosted(&bench, "ceyx").ready_mark();
    std::fs::remove_file(&mark).expect("removed");
    // Nobody can write another one there.
    std::fs::create_dir(&mark).expect("made");
    let (status, begun) = start(&bench, &eva, "ceyx");
    assert_eq!(status, 202, "{begun}");
    let backup = bench.give(&eva, ("POST", "/api/1/backups"), None);
    for (status, problem) in [start(&bench, &eva, "accipiter"), (backup.status, body(&backup))] {
        assert_eq!((status, &problem["code"]), (409, &json!("ORN_ADM_BUSY")));
        assert_eq!(
            (&problem["task"]["task"], &problem["task"]["kind"]),
            (&begun["task"], &json!("service_start"))
        );
        // It takes the time of PRC-2.6 at the most.
        assert!(problem["task"]["expected_end"].is_string(), "{problem}");
    }
    let ended = bench.ended(&eva, begun["task"].as_str().expect("a task"));
    let problem = &ended["problem"];
    assert_eq!(
        (&ended["state"], &problem["code"]),
        (&json!("failed"), &json!("ORN_PRC_SERVICE_DOWN"))
    );
    // The cause, in the language of who pressed it.
    assert_eq!(problem["parameters"]["service"], "Ceyx");
    let cause = problem["parameters"]["cause"].as_str().expect("a cause");
    let silent = bench
        .behind
        .catalogs
        .of(ornis_catalog::Language::of_code("es").expect("Spanish"))
        .expect("a catalog");
    assert_eq!(
        cause,
        silent.render(&ornis_catalog::Message::new(ornis_catalog::Key::SERVICE_DOWN_SILENT))
    );
    // Then another one may begin.
    assert_eq!(start(&bench, &eva, "accipiter").0, 202);
}

/// The test of the week has no journal, and holds the backups all the same.
#[test]
fn adm_7_1_a_backup_that_the_weekly_test_holds_names_it() {
    let bench = Bench::new("weekly");
    let eva = bench.enter("eva");
    let begun = body(&bench.give(&eva, ("POST", "/api/1/backups"), None));
    bench.ended(&eva, begun["task"].as_str().expect("a task"));
    let (go_on, goes_on) = channel::<()>();
    let (is_there, there) = channel::<()>();
    let waits = Box::new(move || {
        let _there = is_there.send(());
        let _end = goes_on.recv_timeout(Duration::from_secs(60));
    });
    *bench.world.happens.lock().expect("no panic") = Some(("check", waits));
    // The week ends.
    bench.clock.advance(Duration::from_secs(8 * 24 * 60 * 60));
    let eva = bench.enter("eva");
    // Pressed once the test is there: a backup that began before it would hold it.
    there.recv_timeout(Duration::from_secs(60)).expect("the test goes on");
    let answer = bench.give(&eva, ("POST", "/api/1/backups"), None);
    let task = body(&answer)["task"].clone();
    assert_eq!((answer.status, &task["kind"]), (409, &json!("restore_test")));
    assert_eq!(
        (task["task"].as_str().map(str::len), &task["expected_end"]),
        (Some(32), &Value::Null)
    );
    // "See the task" leads to it, also once it ends.
    let task = task["task"].as_str().expect("an identifier").to_owned();
    let seen = body(&bench.ask(&eva, &format!("/api/1/tasks/{task}")));
    assert_eq!(
        (
            &seen["state"],
            &seen["kind"],
            &seen["started_by"],
            seen["started"].is_string()
        ),
        (&json!("running"), &json!("restore_test"), &Value::Null, true),
        "{seen}"
    );
    drop(go_on);
    let ended = bench.ended(&eva, &task);
    assert_eq!(
        (&ended["state"], &ended["problem"]),
        (&json!("finished"), &Value::Null),
        "{ended}"
    );
}
