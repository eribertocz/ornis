//! `ornis run` inside the test: its errors, what it settles and what it watches.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis::arguments::{Command, Folders, parse};
use ornis::run::{FAILED, STOPPED};
use ornis_catalog::{Catalogs, ErrorKey, ErrorMessage, Language};
use ornis_durable::{Disk, Fault, FileName, Level, Room, SimulatedDisk, SystemDisk};
use ornis_notices::{Cause, DiskLevel};
use std::ffi::OsString;
use std::sync::Arc;
use std::time::Duration;
use support::{PLENTY, Program, folders, notices, write_state};

const RECORD: &[u8] = include_bytes!("../../ornis-record/contract/examples/record-1.jsonl");
const HEAD: &[u8] = include_bytes!("../../ornis-record/contract/examples/record-head-1.json");
const JOURNAL: &[u8] = include_bytes!("../../ornis-task/contract/examples/task-1.json");
const HOLD: &[u8] = include_bytes!("../../ornis-task/contract/examples/hold-1.json");

fn exists(folders: &Folders, name: &str) -> bool {
    folders.state.join(name).exists()
}

/// Run `test` to its end.
fn block_on<T>(test: impl Future<Output = T>) -> T {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build();
    runtime.expect("a runtime").block_on(test)
}

/// Run `test` to its end, with a clock that jumps to the next wait.
fn block_on_paused<T>(test: impl Future<Output = T>) -> T {
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().start_paused(true).build();
    runtime.expect("a runtime").block_on(test)
}

#[test]
fn prc_7_5_the_arguments_are_the_two_folders_or_the_version() {
    let read = |line: &str| parse(line.split_whitespace().map(OsString::from));
    let expected = Some(Command::Run(Folders {
        configuration: "a".into(),
        state: "b".into(),
    }));
    assert_eq!(read("run --configuration a --state b"), expected);
    assert_eq!(read("run --state b --configuration a"), expected);
    assert_eq!(read("--version"), Some(Command::Version));
    assert_eq!(read("allow-new-recovery-key"), Some(Command::AllowNewRecoveryKey));
    for wrong in [
        "",
        "run",
        "run --state b",
        "run --configuration a",
        "run --configuration a --state",
        "run --configuration a --state b --state c",
        "run --configuration a --state b c",
        "run a b",
        "--version run",
        "allow-new-recovery-key yes",
        "stop",
    ] {
        assert_eq!(read(wrong), None, "{wrong}");
    }
    assert_eq!(
        parse(["run", "--configuration", "", "--state", "b"].map(OsString::from)),
        None
    );
}

#[test]
fn prc_7_5_and_cfg_1_1_an_invalid_configuration_is_told_and_exits_1() {
    block_on(async {
        let folders = folders("invalid", Some("[schedule]\nquiet_hour = '25:00'\n[mail]\nport = 25\n"));
        let program = Program::new();
        let (code, shown) = program.run(&folders, "es", async {}).await;
        assert_eq!(code, FAILED);
        let file = folders.configuration.join("ornis.toml").display().to_string();
        let error = |key, name: &str, line: &str| {
            ErrorMessage::new(key, Some("ORN_CFG_INVALID"))
                .with("file", file.clone())
                .with("key", name)
                .with("line", line)
        };
        let errors = [
            error(ErrorKey::CONFIGURATION_KEY_UNKNOWN, "mail.port", "4")
                .with("keys", "mail.security, mail.sender, mail.server, mail.user"),
            error(ErrorKey::CONFIGURATION_VALUE_INVALID, "schedule.quiet_hour", "2").with("forms", "\"02:30\""),
        ];
        let catalogs = Catalogs::read().expect("the catalogs");
        let spanish = catalogs
            .of(Language::of_code("es").expect("Spanish"))
            .expect("a catalog");
        let expected = errors.map(|error| spanish.render_error(&error).line() + "\n").concat();
        assert_eq!(shown, expected);
        let lines = program.log.lines();
        assert!(
            lines
                .iter()
                .all(|line| line.level == Level::Error && line.task.is_none())
        );
        assert_eq!(lines.len(), 2);
        assert!(lines[0].message.starts_with("Line 4 of the file ") && lines[0].message.ends_with("[ORN_CFG_INVALID]"));
        let written = std::fs::read_dir(&folders.state).expect("the state folder").count();
        assert_eq!(written, 0, "nothing is written before the configuration is valid");
    });
}

#[test]
fn prc_7_5_it_starts_and_stops_cleanly() {
    block_on(async {
        let folders = folders("clean", Some(""));
        write_state(&folders, "record.jsonl", RECORD);
        write_state(&folders, "record-head.json", HEAD);
        let program = Program::new();
        for _ in 0..2 {
            let (code, shown) = program.run(&folders, "en", async {}).await;
            assert_eq!((code, shown.as_str()), (STOPPED, ""));
        }
        assert_eq!(
            program.messages(),
            ["ornis started", "ornis stopped", "ornis started", "ornis stopped"]
        );
        assert_eq!(notices(&folders), []);
    });
}

#[test]
fn prc_7_6_case_7g_a_state_folder_that_cannot_be_used_ends_the_start_unchanged() {
    block_on(async {
        let unusable = async |folders: &Folders| {
            let (code, shown) = Program::new().run(folders, "en", async {}).await;
            assert_eq!(code, FAILED);
            assert!(
                shown.starts_with("The state folder ") && shown.ends_with(" [ORN_PRC_STATE_UNUSABLE]\n"),
                "{shown}"
            );
        };
        let mut missing = folders("missing", Some(""));
        missing.state = missing.state.join("absent");
        unusable(&missing).await;
        assert!(!missing.state.exists());
        // A file that the account cannot open for writing, on every system and for every account.
        let closed = folders("closed", Some(""));
        std::fs::create_dir(closed.state.join("run.lock")).expect("a folder in its place");
        unusable(&closed).await;

        for name in ["notices.json", "schedule.json", "task.json", "hold.json"] {
            for content in [&b"{\"version\":2}\n"[..], b"{\"version\":1,\"wor", b""] {
                let folders = folders("unknown", Some(""));
                write_state(&folders, name, content);
                let (code, shown) = Program::new().run(&folders, "en", async {}).await;
                assert_eq!(code, FAILED);
                assert!(
                    shown.starts_with(&format!("The file {name} of the state folder is damaged")),
                    "{shown}"
                );
                assert!(shown.ends_with(" [ORN_PRC_STATE_UNKNOWN]\n"), "{shown}");
                assert_eq!(std::fs::read(folders.state.join(name)).expect("still there"), content);
            }
        }
    });
}

#[cfg(unix)]
#[test]
fn prc_7_4_the_state_folder_is_closed_to_every_other_account() {
    block_on(async {
        use std::os::unix::fs::PermissionsExt;
        let folders = folders("private", Some(""));
        let open = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(&folders.state, open).expect("changed");
        assert_eq!(Program::new().run(&folders, "en", async {}).await.0, STOPPED);
        let mode = |path: &std::path::Path| std::fs::metadata(path).expect("there").permissions().mode() & 0o777;
        assert_eq!(mode(&folders.state), 0o700);
        assert_eq!(mode(&folders.state.join("run.lock")), 0o600);
    });
}

#[test]
fn prc_7_11_case_7l_a_folder_of_others_is_not_taken() {
    block_on(async {
        for (test, content) in [("others-file", "notes.txt"), ("others-folder", "documents/notes.txt")] {
            let folders = folders(test, Some(""));
            let path = folders.state.join(content);
            std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            std::fs::write(&path, b"of others").expect("written");
            #[cfg(unix)]
            let mode = || {
                use std::os::unix::fs::PermissionsExt;
                std::fs::metadata(&folders.state).expect("there").permissions().mode() & 0o7777
            };
            #[cfg(unix)]
            {
                let shared = std::os::unix::fs::PermissionsExt::from_mode(0o1777);
                std::fs::set_permissions(&folders.state, shared).expect("changed");
            }
            let (code, shown) = Program::new().run(&folders, "en", async {}).await;
            assert_eq!(code, FAILED);
            assert!(shown.ends_with(" [ORN_PRC_STATE_UNUSABLE]\n"), "{shown}");
            #[cfg(unix)]
            assert_eq!(mode(), 0o1777);
            assert_eq!(std::fs::read_dir(&folders.state).expect("readable").count(), 1);
            assert_eq!(std::fs::read(&path).expect("readable"), b"of others");
        }
    });
}

#[cfg(unix)]
#[test]
fn prc_7_11_case_7l_the_files_that_already_existed_become_private() {
    block_on(async {
        use std::os::unix::fs::PermissionsExt;
        // A record alone says that the folder is of `ornis`.
        for marked in [true, false] {
            let folders = folders("older-files", Some(""));
            write_state(&folders, "record.jsonl", RECORD);
            write_state(&folders, "record-head.json", HEAD);
            write_state(&folders, "reserve", b"");
            if !marked {
                std::fs::remove_file(folders.state.join("run.lock")).expect("removed");
            }
            let open = |path: &std::path::Path, mode| {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("changed");
            };
            let files = ["record.jsonl", "record-head.json", "reserve"].map(|name| folders.state.join(name));
            files.iter().for_each(|file| open(file, 0o644));
            open(&folders.state, 0o777);
            assert_eq!(Program::new().run(&folders, "en", async {}).await.0, STOPPED);
            let mode = |path: &std::path::Path| std::fs::metadata(path).expect("there").permissions().mode() & 0o7777;
            assert_eq!(files.map(|file| mode(&file)), [0o600; 3]);
            assert_eq!(mode(&folders.state), 0o700);
        }
    });
}

#[cfg(unix)]
#[test]
fn prc_7_11_a_state_folder_whose_files_are_links_is_not_used() {
    block_on(async {
        use std::os::unix::fs::PermissionsExt;
        for linked in ["run.lock", "record.jsonl", "notices.json"] {
            let folders = folders("linked-files", Some(""));
            write_state(&folders, "record.jsonl", RECORD);
            let outside = folders.state.with_file_name("outside");
            std::fs::write(&outside, b"").expect("written");
            std::fs::set_permissions(&outside, std::fs::Permissions::from_mode(0o644)).expect("changed");
            let path = folders.state.join(linked);
            let _absent = std::fs::remove_file(&path);
            std::os::unix::fs::symlink(&outside, &path).expect("a link");
            let (code, shown) = Program::new().run(&folders, "en", async {}).await;
            assert_eq!(code, FAILED, "{linked}");
            assert!(shown.ends_with(" [ORN_PRC_STATE_UNUSABLE]\n"), "{shown}");
            let metadata = std::fs::metadata(&outside).expect("there");
            assert_eq!(
                (metadata.permissions().mode() & 0o777, metadata.len()),
                (0o644, 0),
                "{linked}"
            );
        }
    });
}

#[test]
fn prc_8_5_a_task_without_room_for_its_entry_ends_while_the_program_runs() {
    block_on_paused(async {
        let folders = folders("room", Some(""));
        let disk = SimulatedDisk::new();
        let name = |text| FileName::new(text).expect("a file name");
        let journal = String::from_utf8(JOURNAL.to_vec()).expect("text");
        let undone = "{\"phase\":\"settling\",\"outcome\":\"undone\"}";
        let journal = journal.replace("{\"phase\":\"applying\",\"step\":\"two\"}", undone);
        for (file, content) in [("run.lock", ""), ("task.json", journal.as_str())] {
            disk.write(&name(file), content.as_bytes()).expect("written");
        }
        disk.write(&name("hold.json"), HOLD).expect("written");
        let exists = |file| disk.read(&name(file)).expect("readable").is_some();
        disk.fault_at(0, Fault::TakeAfter(0));
        let minute = || tokio::time::sleep(Duration::from_secs(61));
        let stop = async {
            minute().await;
            assert!(!exists("hold.json"), "the services work");
            assert!(exists("task.json"));
            let record = disk.read(&name("record.jsonl")).expect("readable");
            assert!(record.unwrap_or_default().is_empty());
            disk.make_room();
            minute().await;
            assert!(!exists("task.json"));
            let record = disk.read(&name("record.jsonl")).expect("readable").expect("a record");
            let record = String::from_utf8(record).expect("text");
            assert_eq!(record.lines().count(), 1);
            assert!(record.contains("\"task.settled\"") && record.contains("\"outcome\":\"undone\""));
        };
        let program = Program::new();
        let (code, shown) = program.run_on(Arc::new(disk.clone()), &folders, "en", stop).await;
        assert_eq!((code, shown.as_str()), (STOPPED, ""));
    });
}

#[cfg(unix)]
#[test]
fn prc_7_6_case_7g_a_state_folder_without_permission_ends_the_start() {
    block_on(async {
        use std::os::unix::fs::PermissionsExt;
        let folders = folders("permission", Some(""));
        let allow = |mode| {
            let permissions = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&folders.state, permissions).expect("changed");
        };
        allow(0o500);
        let probe = folders.state.join("probe");
        let refused = std::fs::write(&probe, b"").is_err();
        let _absent = std::fs::remove_file(probe);
        let (code, shown) = Program::new().run(&folders, "en", async {}).await;
        allow(0o700);
        // The administrator of the system may write everywhere; any other account may not.
        assert_eq!(
            code == FAILED && shown.contains("[ORN_PRC_STATE_UNUSABLE]"),
            refused,
            "{shown}"
        );
    });
}

#[test]
fn prc_7_6_case_7f_a_second_run_changes_nothing_of_the_task_of_the_first() {
    block_on(async {
        let folders = folders("second", Some(""));
        let disk = SystemDisk::new(&folders.state);
        let name = FileName::new("run.lock").expect("a name");
        let first = disk.lock(&name).expect("no failure").expect("the lock");
        write_state(&folders, "task.json", JOURNAL);
        write_state(&folders, "hold.json", HOLD);
        let before = disk.files().expect("files");
        let (code, shown) = Program::new().run(&folders, "en", async {}).await;
        assert_eq!(code, FAILED);
        assert!(
            shown.starts_with("Another ornis is already using the state folder "),
            "{shown}"
        );
        assert!(shown.ends_with(" [ORN_PRC_ALREADY_RUNNING]\n"), "{shown}");
        assert_eq!(disk.files().expect("files"), before);
        assert_eq!(
            std::fs::read(folders.state.join("task.json")).expect("the journal"),
            JOURNAL
        );
        drop(first);
        assert_eq!(Program::new().run(&folders, "en", async {}).await.0, STOPPED);
    });
}

#[test]
fn adm_6_5_case_7c_an_altered_record_starts_with_its_notice_until_it_is_reviewed() {
    block_on(async {
        let folders = folders("altered", Some(""));
        let altered = String::from_utf8(RECORD.to_vec())
            .expect("text")
            .replace("person-2", "person-3");
        write_state(&folders, "record.jsonl", altered.as_bytes());
        write_state(&folders, "record-head.json", HEAD);
        let program = Program::new();
        // The change came after the review of the example, which does not cover it (ADM-6.6).
        for _ in 0..2 {
            let (code, _) = program.run(&folders, "en", async {}).await;
            assert_eq!(
                (code, notices(&folders)),
                (STOPPED, vec![Cause::RecordAltered { entry: 3 }])
            );
        }
        let kept = std::fs::read(folders.state.join("record.jsonl")).expect("the record");
        assert_eq!(kept, altered.as_bytes());
        // Whole again, the notice stays: only the review of an administrator solves it.
        write_state(&folders, "record.jsonl", RECORD);
        program.run(&folders, "en", async {}).await;
        assert_eq!(notices(&folders).len(), 1);
    });
}

#[test]
fn prc_7_2_a_task_that_cannot_be_settled_is_told_and_keeps_its_hold() {
    block_on(async {
        let folders = folders("unsettled", Some(""));
        write_state(&folders, "task.json", JOURNAL);
        write_state(&folders, "hold.json", HOLD);
        let program = Program::new();
        let (code, shown) = program.run(&folders, "en", async {}).await;
        assert_eq!(code, STOPPED);
        assert!(
            shown.starts_with("The task invented could not be undone completely."),
            "{shown}"
        );
        assert!(exists(&folders, "hold.json") && exists(&folders, "task.json"));

        // One that had not begun its first step needs no assistant, and is undone.
        let checking = String::from_utf8(JOURNAL.to_vec()).expect("text");
        let checking = checking.replace("{\"phase\":\"applying\",\"step\":\"two\"}", "{\"phase\":\"checking\"}");
        write_state(&folders, "task.json", checking.as_bytes());
        let (code, shown) = program.run(&folders, "en", async {}).await;
        assert_eq!((code, shown.as_str()), (STOPPED, ""));
        assert!(!exists(&folders, "hold.json") && !exists(&folders, "task.json"));
        let record = std::fs::read_to_string(folders.state.join("record.jsonl")).expect("the record");
        assert!(record.contains("\"action\":\"task.settled\"") && record.contains("\"outcome\":\"undone\""));
    });
}

#[test]
fn adm_7_1_a_task_that_runs_in_another_process_is_named_with_its_end() {
    block_on(async {
        let folders = folders("busy", Some(""));
        let disk = SystemDisk::new(&folders.state);
        let _held = disk
            .lock(&FileName::new("lock").expect("a name"))
            .expect("no failure")
            .expect("the lock");
        write_state(&folders, "task.json", JOURNAL);
        let (code, shown) = Program::new().run(&folders, "en", async {}).await;
        assert_eq!(code, FAILED);
        let expected = "Another task is running: invented. Expected end: 2027-01-15 03:10 (America/Bogota). \
                    Wait until it ends, and try again. [ORN_ADM_BUSY]\n";
        assert_eq!(shown, expected);
    });
}

/// The console of the run before may still start a service, which has no journal: the program waits, and a stop is heard meanwhile.
#[test]
fn adm_7_1_a_start_waits_for_a_lock_without_a_journal() {
    block_on(async {
        for is_given_back in [true, false] {
            let folders = folders("held", Some(""));
            let lock = FileName::new("lock").expect("a name");
            let held = SystemDisk::new(&folders.state).lock(&lock).expect("no failure");
            let held = held.expect("the lock");
            // The folder is of `ornis`, that ran before.
            write_state(&folders, "record.jsonl", RECORD);
            write_state(&folders, "record-head.json", HEAD);
            let program = Program::new();
            // Once, however often it looks.
            let waiting = "a task of before still holds the lock; the start waits for it";
            let stop = async {
                tokio::time::sleep(Duration::from_secs(3)).await;
                assert_eq!(program.messages(), [waiting]);
                if is_given_back {
                    drop(held);
                    tokio::time::sleep(Duration::from_secs(2)).await;
                }
            };
            let (code, shown) = program.run(&folders, "en", stop).await;
            assert_eq!((code, shown.as_str()), (STOPPED, ""));
            let expected: &[&str] = if is_given_back {
                &[waiting, "ornis started", "ornis stopped"]
            } else {
                &[waiting]
            };
            assert_eq!(program.messages(), expected);
        }
    });
}

#[test]
fn prc_8_2_and_prc_4_4_the_disk_and_the_clock_are_watched_every_minute() {
    block_on_paused(async {
        let folders = folders("watched", Some(""));
        write_state(
            &folders,
            "schedule.json",
            b"{\"version\":1,\"work\":{},\"trusted\":\"2027-01-15T07:59:00.000Z\"}\n",
        );
        let program = Program::new();
        let disk = |level| Cause::DiskRoom {
            folder: "/state".into(),
            level,
        };
        let minute = || tokio::time::sleep(Duration::from_secs(61));
        let stop = async {
            minute().await;
            assert_eq!(notices(&folders), []);
            let room = |free| Ok(Room { free, ..PLENTY });
            for (free, level) in [(19_000_000_000, DiskLevel::Low), (1_999_999_999, DiskLevel::AlmostFull)] {
                program.room.set(room(free));
                minute().await;
                assert_eq!(notices(&folders), [disk(level)]);
            }
            program.room.set(Ok(PLENTY));
            program.clock.move_system_clock(std::time::SystemTime::UNIX_EPOCH);
            minute().await;
            assert_eq!(notices(&folders), [Cause::ClockMoved]);
        };
        let (code, _) = program.run(&folders, "en", stop).await;
        assert_eq!(code, STOPPED);
    });
}
