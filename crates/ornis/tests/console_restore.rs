//! Restoring from the console (BKP-5): the file and its sheet, the order, the answers of the session that drives it, and the undo.
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/console.rs"]
mod support;

use ornis::restore::NotRestored;
use ornis_access::Assignment;
use ornis_durable::{Disk, FileName};
use ornis_identity::IdentityProvider;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use support::restores::{World, subject};
use support::{Bench, Browser, body};

const RESTORE: (&str, &str) = ("POST", "/api/1/restore");

/// Make a backup from the console: the folder and the name of its file.
fn back_up(bench: &Bench, browser: &Browser) -> (String, String) {
    let begun = body(&bench.give(browser, ("POST", "/api/1/backups"), None));
    let ended = bench.ended(browser, begun["task"].as_str().expect("a task"));
    assert_eq!(ended["state"], "finished", "{ended}");
    let files = bench.read(browser, "/api/1/restore/files");
    let first = &files["files"][0];
    let text = |name: &str| first[name].as_str().expect(name).to_owned();
    (text("folder"), text("file"))
}

/// Give `file` and its sheet, and wait until it was read: what the page says of it.
fn check(bench: &Bench, browser: &Browser, (folder, file): &(String, String), key: Option<&str>) -> Value {
    let sheet = bench.world.sheet();
    let recovery = key.unwrap_or(&sheet.recovery).to_lowercase();
    let content = json!({ "folder": folder, "file": file, "recovery": recovery, "check_code": sheet.check_code });
    assert_eq!(
        bench
            .give(browser, ("POST", "/api/1/restore/check"), Some(content))
            .status,
        204
    );
    until("it is read", || {
        let checked = bench.read(browser, "/api/1/restore")["checked"].clone();
        (checked["state"] != "reading").then_some(checked)
    })
}

fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(40);
    while Instant::now() < end {
        if let Some(found) = found() {
            return found;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never: {what}")
}

fn order(file: &str) -> Option<Value> {
    Some(json!({ "file": file, "without": null }))
}

/// Every text of a secret that was typed is nowhere of the computer, nor in what the page asks.
fn is_nowhere(bench: &Bench, browser: &Browser) {
    let key = bench.world.sheet().recovery.to_string();
    let state = &bench.world.rotating.computer.state;
    for (name, _) in state.files().expect("files") {
        let content = state.read(&name).expect("read").unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&content).to_uppercase().contains(&key),
            "{}",
            name.as_str()
        );
    }
    let lines = bench.log.lines().into_iter().map(|line| format!("{line:?}"));
    let seen = bench.read(browser, "/api/1/restore").to_string();
    assert!(lines.chain([seen]).all(|text| !text.to_uppercase().contains(&key)));
}

#[test]
fn bkp_5_1_only_the_backups_of_a_folder_are_listed_and_a_wrong_key_is_told() {
    let bench = Bench::new("restore-files");
    let eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    let files = bench.read(&eva, "/api/1/restore/files");
    assert_eq!(
        (&files["path"], files["files"].as_array().map(Vec::len)),
        (&json!(file.0), Some(1))
    );
    let elsewhere = bench.read(&eva, "/api/1/restore/files?folder=%2Fetc");
    assert_eq!(elsewhere["files"], json!([]), "no name of a disk is ever in the answer");
    for (folder, name) in [
        (file.0.as_str(), "../record.jsonl"),
        ("/etc", "passwd"),
        (&file.0, "ornis-folder.json"),
    ] {
        let content = json!({ "folder": folder, "file": name, "recovery": "a", "check_code": "b" });
        assert_eq!(
            bench.give(&eva, ("POST", "/api/1/restore/check"), Some(content)).status,
            404,
            "{name}"
        );
    }
    let other = World::new("console-other-key").sheet().recovery;
    let refused = check(&bench, &eva, &file, Some(&other));
    assert_eq!(
        (&refused["state"], &refused["problem"]["code"]),
        (&json!("refused"), &json!("ORN_BKP_KEY_WRONG")),
        "{refused}"
    );
    assert_eq!(
        bench.give(&eva, RESTORE, order(&file.1)).status,
        404,
        "nothing was read"
    );
    let ready = check(&bench, &eva, &file, None);
    assert_eq!(
        (&ready["state"], &ready["part"], &ready["found"]["over"]),
        (&json!("ready"), &json!(100), &json!(true)),
        "{ready}"
    );
    // The file is of the session that gave it, and of no other one of the same person.
    let again = bench.enter("eva");
    assert_eq!(bench.read(&again, "/api/1/restore")["checked"], Value::Null);
    assert_eq!(bench.give(&again, RESTORE, order(&file.1)).status, 404);
    is_nowhere(&bench, &eva);
    // One that it gives is beside that, and takes no place of it.
    assert_eq!(check(&bench, &again, &file, None)["state"], "ready");
    assert_eq!(bench.read(&eva, "/api/1/restore")["checked"]["state"], "ready");
    assert_eq!(bench.give(&eva, ("DELETE", "/api/1/restore/check"), None).status, 204);
    assert_eq!(bench.read(&eva, "/api/1/restore")["checked"], Value::Null);
    // What was typed leaves the memory with its session, which nobody has to ask for, and with its time.
    let shown = &bench.behind.shown;
    let forget = || bench.behind.forget_late(|session| bench.console.lasts(session));
    forget();
    assert_eq!(shown.files(), 1, "that of the session that goes on");
    assert_eq!(bench.give(&again, ("DELETE", "/api/1/session"), None).status, 204);
    forget();
    assert_eq!(shown.files(), 0);
    assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
    bench.clock.advance(Duration::from_secs(30 * 60));
    forget();
    assert_eq!(shown.files(), 0);
}

#[test]
fn bkp_5_1_and_prc_5_2_case_29d_another_folder_is_only_read_and_a_wrong_path_opens_nothing() {
    let bench = Bench::new("restore-other-folder");
    let eva = bench.enter("eva");
    let (in_use, _) = back_up(&bench, &eva);
    let computer = &bench.world.rotating.computer;
    computer.done();
    let other = if cfg!(windows) { r"E:\copies" } else { "/mnt/other" };
    let (disk, room) = (computer.disk.clone(), computer.room.clone());
    computer.volumes.connect(other, disk.clone(), room.clone());
    let look = |folder: &str| {
        let folder: String = folder.bytes().map(|byte| format!("%{byte:02X}")).collect();
        bench.read(&eva, &format!("/api/1/restore/files?folder={folder}"))["files"].clone()
    };
    assert_eq!(look(other).as_array().map(Vec::len), Some(1));
    assert_eq!(computer.done(), [format!("let read {other:?}")], "and nothing else");
    assert_eq!(bench.read(&eva, "/api/1/backups/settings")["in_use"], in_use.as_str());
    let (seen, wrong) = (
        computer.volumes.seen(),
        [
            r"\\host\share",
            r"\\?\C:\x",
            r"\\.\pipe\x",
            "mnt/other",
            "/mnt/../mnt/other",
            "//host/../share",
        ],
    );
    for wrong in wrong {
        computer.volumes.connect(wrong, disk.clone(), room.clone());
        assert_eq!(look(wrong), json!([]), "{wrong}");
        let content = json!({ "folder": wrong, "file": "x", "recovery": "a", "check_code": "b" });
        assert_eq!(
            bench.give(&eva, ("POST", "/api/1/restore/check"), Some(content)).status,
            404
        );
        for (path, content) in [
            (
                "/api/1/backups/settings",
                json!({ "folder": wrong, "daily": 7, "weekly": 4 }),
            ),
            ("/api/1/backups/seals", json!({ "choice": "folder", "folder": wrong })),
        ] {
            let refused = bench.give(&eva, ("PUT", path), Some(content));
            assert_eq!(
                (refused.status, &body(&refused)["code"]),
                (409, &json!("ORN_PRC_FOLDER_REFUSED")),
                "{wrong}"
            );
        }
    }
    assert_eq!(computer.volumes.seen(), seen, "nothing was opened");
    assert_eq!(computer.done(), Vec::<String>::new(), "nor asked of the updater");
}

#[test]
fn bkp_5_2_and_bkp_5_5_case_16_a_restore_and_its_undo_are_ordered_from_the_console() {
    let bench = Bench::new("restore-undo");
    let mut eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    bench.world.write("of the second day");
    bench.clock.advance(Duration::from_secs(60));
    assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
    let task = bench
        .give_confirmed((&mut eva, "eva"), RESTORE, order(&file.1))
        .expect_err("a task");
    assert_eq!(bench.read(&eva, "/api/1/restore")["task"], task.as_str());
    let other = bench.enter("eva");
    let bench = bench.restore_meanwhile(|bench| {
        // Every other order waits, and the progress is seen by who had its role.
        let refused = bench.give(&eva, ("POST", "/api/1/backups"), None);
        assert_eq!((refused.status, &body(&refused)["code"]), (409, &json!("ORN_ADM_BUSY")));
        assert_eq!(bench.ask(&other, "/api/1/restore").status, 500);
    });
    let ended = bench.read(&eva, &format!("/api/1/tasks/{task}"));
    assert_eq!(
        (&ended["state"], &ended["kind"]),
        (&json!("finished"), &json!("restore")),
        "{ended}"
    );
    assert_eq!(ended["steps"].as_array().map(Vec::len), Some(8));
    assert_eq!(bench.world.written(), "of the first day");
    let restore = bench.read(&eva, "/api/1/restore");
    assert_eq!(
        (&restore["checked"], &restore["outcome"]["task"]),
        (&Value::Null, &json!(task)),
        "{restore}"
    );
    assert_eq!(
        (&restore["undo"]["needs_sheet"], &restore["undo"]["file"]),
        (&json!(false), &restore["outcome"]["archive"])
    );
    let none = Some(json!({ "recovery": null, "check_code": null, "without": null }));
    let undone = bench.give_confirmed((&mut eva, "eva"), ("POST", "/api/1/restore/undo"), none);
    let undone = undone.expect_err("a task");
    let bench = bench.restore_meanwhile(|_| {});
    let ended = bench.read(&eva, &format!("/api/1/tasks/{undone}"));
    assert_eq!(
        (&ended["state"], &ended["kind"]),
        (&json!("finished"), &json!("restore_undo")),
        "{ended}"
    );
    assert_eq!(bench.world.written(), "of the second day");
    let order = ("DELETE", "/api/1/restore/archive");
    let deleted = bench.give_confirmed((&mut eva, "eva"), order, None).expect("no task");
    assert_eq!(deleted["state"], "done", "{deleted}");
    // The archive of the first restore is a backup to restore, and no undo of the second one (BKP-5.5, case 29b).
    assert_eq!(bench.read(&eva, "/api/1/restore")["undo"], Value::Null);
    let files = bench.read(&eva, "/api/1/restore/files");
    let kinds = files["files"].as_array().expect("files").iter().map(|one| &one["kind"]);
    assert_eq!(kinds.filter(|kind| *kind == "archive").count(), 1, "{files}");
    assert_eq!(bench.give(&eva, order, None).status, 404);
}

/// A backup without any entry of the record: nobody knows what was done after it.
fn without_a_record(test: &str) -> Bench {
    let world = World::new(&format!("console-{test}"));
    world.add("leo", Assignment::Author);
    for file in ["record.jsonl", "record-head.json"] {
        let name = FileName::new(file).expect("a name");
        world.rotating.computer.state.remove(&name).expect("removed");
    }
    Bench::of(world)
}

#[test]
fn bkp_5_6_only_the_session_that_ordered_it_answers_who_goes_on_signing_in() {
    let bench = without_a_record("restore-list");
    let mut eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    let other = bench.enter("eva");
    assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
    let task = bench
        .give_confirmed((&mut eva, "eva"), RESTORE, order(&file.1))
        .expect_err("a task");
    let people = ("POST", "/api/1/restore/people");
    let off = || Some(json!({ "deactivated": ["leo"] }));
    let bench = bench.restore_meanwhile(|bench| {
        let question = until("it asks", || {
            let restore = bench.read(&eva, "/api/1/restore");
            (restore["question"] != Value::Null).then(|| restore["question"].clone())
        });
        assert_eq!(
            (&question["about"], question["people"].as_array().map(Vec::len)),
            (&json!("people"), Some(2)),
            "{question}"
        );
        assert_eq!(bench.read(&eva, &format!("/api/1/tasks/{task}"))["question"], "people");
        // Another session of an administrator neither reads the list nor answers it.
        assert_eq!(bench.ask(&other, "/api/1/restore").status, 500);
        assert_eq!(bench.give(&other, people, off()).status, 409);
        let unknown = Some(json!({ "deactivated": ["nobody"] }));
        assert_eq!(bench.give(&eva, people, unknown).status, 404);
        let wrong = Some(json!({ "person": "leo" }));
        assert_eq!(
            bench.give(&eva, ("PUT", "/api/1/restore/administrator"), wrong).status,
            404,
            "it asks something else"
        );
        assert_eq!(bench.give(&eva, people, off()).status, 204);
    });
    assert_eq!(bench.read(&eva, &format!("/api/1/tasks/{task}"))["state"], "finished");
    let all = bench.read(&eva, "/api/1/people");
    let leo = all["people"]
        .as_array()
        .expect("people")
        .iter()
        .find(|one| one["person"] == "leo");
    assert_eq!(leo.expect("still there")["state"], "deactivated");
    assert_eq!(
        bench
            .actions(0)
            .iter()
            .filter(|action| *action == "person.deactivated")
            .count(),
        1
    );
}

#[test]
fn bkp_5_6_who_takes_every_administrator_off_names_one_or_creates_it_before_a_service_opens() {
    for creates in [false, true] {
        let bench = without_a_record(&format!("restore-administrator-{creates}"));
        let mut eva = bench.enter("eva");
        let file = back_up(&bench, &eva);
        assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
        let task = bench
            .give_confirmed((&mut eva, "eva"), RESTORE, order(&file.1))
            .expect_err("a task");
        let path = "/api/1/restore/administrator";
        let bench = bench.restore_meanwhile(|bench| {
            let asks = |about: &str| {
                until(about, || {
                    let question = bench.read(&eva, "/api/1/restore")["question"].clone();
                    (question["about"] == about).then_some(question)
                })
            };
            asks("people");
            let off = Some(json!({ "deactivated": ["eva"] }));
            assert_eq!(bench.give(&eva, ("POST", "/api/1/restore/people"), off).status, 204);
            let question = asks("administrator");
            assert_eq!(question["people"][0]["person"], "leo");
            assert!(
                !bench.world.rotating.computer.stopped().is_empty(),
                "nothing opens before"
            );
            if !creates {
                let refused = Some(json!({ "person": "eva" }));
                assert_eq!(
                    bench.give(&eva, ("PUT", path), refused).status,
                    404,
                    "who was taken off"
                );
                assert_eq!(
                    bench.give(&eva, ("PUT", path), Some(json!({ "person": "leo" }))).status,
                    204
                );
                return;
            }
            assert_eq!(bench.ask(&eva, "/restore/administrator").header("location"), Some("/"));
            // Asked twice, one person is left.
            for name in ["Nora", "Noa"] {
                let content = Some(json!({ "name": name }));
                assert_eq!(bench.give(&eva, ("POST", path), content).status, 204, "{name}");
            }
            let opened = bench.ask(&eva, "/restore/administrator");
            let page = opened.header("location").expect("the provider").to_owned();
            assert!(
                page.starts_with(support::restores::ISSUER) && page.contains("/lc/"),
                "{page}"
            );
            assert_eq!(
                bench.ask(&eva, "/restore/administrator").header("location"),
                Some("/"),
                "once"
            );
            let code = page.rsplit('/').next().expect("a code");
            let provider = &bench.world.rotating.provider;
            assert!(provider.use_code(&ornis_identity::Secret::new(code.to_owned())));
            let accounts = provider.accounts().expect("accounts");
            let noa = accounts
                .iter()
                .find(|account| account.user_name.starts_with("noa"))
                .expect("Noa");
            provider.add_passkey(&noa.subject).expect("a passkey");
            assert!(bench.log.lines().iter().all(|line| !format!("{line:?}").contains(code)));
        });
        // Each answer is an entry of the record (ADM-1.4).
        let answers: &[(&str, usize)] = if creates {
            &[("person.invited", 2), ("person.removed", 1)]
        } else {
            &[("role.changed", 1)]
        };
        for (action, times) in [("person.deactivated", 1)].iter().chain(answers) {
            let said = bench.actions(0).iter().filter(|one| *one == action).count();
            assert_eq!(said, *times, "{action}");
        }
        let people = bench.behind.entrance.people().expect("the people").people();
        assert!(people.present().all(|person| person.name != "Nora"));
        assert!(people.person(&subject("eva")).expect("known").is_deactivated);
        assert_eq!(people.active_administrators(), 1, "{creates}");
        let leo = bench.enter("leo");
        if !creates {
            assert_eq!(bench.read(&leo, &format!("/api/1/tasks/{task}"))["state"], "finished");
        }
    }
}

#[test]
fn bkp_5_13_case_35_the_part_that_cannot_be_read_is_named_and_then_left_out_by_its_person() {
    let bench = Bench::new("restore-partial");
    let mut eva = bench.enter("eva");
    let file = back_up(&bench, &eva);
    bench.world.write("of the second day");
    bench.clock.advance(Duration::from_secs(60));
    assert_eq!(check(&bench, &eva, &file, None)["state"], "ready");
    let without = Some(json!({ "file": file.1, "without": "provider" }));
    assert_eq!(
        bench.give(&eva, RESTORE, without.clone()).status,
        404,
        "no try stopped because of it"
    );
    bench
        .world
        .rotating
        .computer
        .computer()
        .failing
        .insert("ornis-provider-export".into());
    let task = bench
        .give_confirmed((&mut eva, "eva"), RESTORE, order(&file.1))
        .expect_err("a task");
    let bench = bench.restore_meanwhile(|_| {});
    let ended = bench.read(&eva, &format!("/api/1/tasks/{task}"));
    let problem = &ended["problem"];
    assert_eq!(
        (
            &ended["state"],
            &problem["code"],
            &problem["text"],
            &problem["parameters"]["item"]
        ),
        (
            &json!("failed"),
            &json!("ORN_BKP_INCOMPLETE"),
            &json!("error.restore-unreadable"),
            &json!("provider")
        ),
        "{ended}"
    );
    assert_eq!(bench.world.written(), "of the second day", "nothing changed");
    let restore = bench.read(&eva, "/api/1/restore");
    assert_eq!(
        (&restore["unreadable"], &restore["checked"]["state"]),
        (&json!("provider"), &json!("ready"))
    );
    let task = bench
        .give_confirmed((&mut eva, "eva"), RESTORE, without)
        .expect_err("a task");
    let bench = bench.restore_meanwhile(|_| {});
    assert_eq!(bench.read(&eva, &format!("/api/1/tasks/{task}"))["state"], "finished");
    let restore = bench.read(&eva, "/api/1/restore");
    assert_eq!(
        (&restore["outcome"]["partial"], &restore["undo"], &restore["unreadable"]),
        (&json!(true), &Value::Null, &Value::Null),
        "{restore}"
    );
    // Its file is never offered, and who names it hears why it is not restored.
    let files = bench.read(&eva, "/api/1/restore/files").to_string();
    let partial = restore["outcome"]["archive"].as_str().expect("a name");
    assert!(!files.contains(partial));
    let sheet = bench.world.sheet();
    let content =
        json!({ "folder": file.0, "file": partial, "recovery": *sheet.recovery, "check_code": sheet.check_code });
    let refused = bench.give(&eva, ("POST", "/api/1/restore/check"), Some(content));
    assert_eq!(
        (refused.status, &body(&refused)["code"]),
        (409, &json!("ORN_BKP_INCOMPLETE"))
    );
}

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
