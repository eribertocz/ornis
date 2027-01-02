//! The closed list of operations (PRC-5.2), with an invented row in a computer in memory.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_findings::Module;
use ornis_local_call::CallerKind;
use ornis_module::{Layout, Owner, ServiceName};
use ornis_services::{Phase, ServiceManager, SystemError, Unfit};
use ornis_updater::{INSTALLED_FILE, PERMISSION_FILE, Refusal, TABLE_FILE, is_in_a_disk, may_be_chosen};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use support::{FixedSource, ROW, TASK, World, files, table, task};

/// The modules whose ports are closed to other computers.
fn closed_of(world: &World) -> Vec<String> {
    let record = world.kept(ornis_updater::ADDRESS_FILE).unwrap_or_default();
    let closed = record["closed"].as_array().cloned().unwrap_or_default();
    closed
        .iter()
        .map(|name| name.as_str().expect("a name").to_owned())
        .collect()
}

const ACCIPITER: Owner = Owner::Module(Module::Accipiter);

/// The outcome and the reason of `operation`.
fn told(world: &World, operation: &Value) -> (String, String) {
    let answer = world.ask(operation);
    let text = |name: &str| answer[name].as_str().unwrap_or_default().to_owned();
    (text("outcome"), text("reason"))
}

fn refused(reason: &str) -> (String, String) {
    ("refused".into(), reason.into())
}

fn done() -> (String, String) {
    ("done".into(), String::new())
}

#[test]
fn ins_1_2_and_prc_5_4_the_first_row_is_installed_with_every_service_folder_and_secret() {
    let world = World::installed("first");
    assert_eq!(world.rows.current().as_deref(), Some(ROW));
    let services = world.manager.installed();
    for name in [
        "ornis",
        "ornis-updater",
        "ornis-accipiter",
        "ornis-menura",
        "ornis-accipiter-backup",
    ] {
        assert!(services.iter().any(|service| service.name.as_str() == name), "{name}");
    }
    // Nothing starts before the first start of the installation.
    let accipiter = world.manager.status(&ACCIPITER.service()).expect("known");
    assert_eq!(accipiter.phase, Phase::Stopped);
    // The one generated secret of the sheet: 32 bytes in hexadecimal, unique to the installation.
    let secrets = world.ground.secrets();
    let place = world.layout().secrets(ACCIPITER).join("keys.sessions");
    let (owner, secret) = &secrets[&place];
    assert_eq!((secrets.len(), *owner, secret.len()), (1, ACCIPITER, 64));
    assert!(secret.iter().all(u8::is_ascii_hexdigit));
    assert_eq!(world.kept(INSTALLED_FILE).expect("a file")["row"], ROW);
    // The exact bytes of the table (PRC-5.8, 3).
    let kept = world.kept(TABLE_FILE).expect("a table");
    let expected: Value = serde_json::from_slice(&table(&files(), |_| {})).expect("JSON");
    assert_eq!(kept, expected);
    let again = world.updater().install(task(), &FixedSource::new());
    assert_eq!(again, Err(Refusal::AlreadyInstalled));
}

#[test]
fn ins_1_3_a_row_that_is_not_verified_leaves_nothing() {
    let world = World::new("unverified");
    let refusal = Refusal::Unverified("accipiter-0.9.0-linux-x86-64.tar.gz".into());
    let source = FixedSource(Err(refusal.clone()));
    assert_eq!(world.updater().install(task(), &source), Err(refusal));
    assert!(world.is_bare());
}

#[test]
fn prc_5_9_case_19d_a_folder_that_was_there_stops_the_installation() {
    // One that every row has, and one of a module, known only from its sheet.
    for folder in ["var/lib/ornis", "opt/ornis", "etc/ornis/accipiter"] {
        let world = World::new("taken");
        world.ground.take(world.root.join(folder));
        let refusal = world
            .updater()
            .install(task(), &FixedSource::new())
            .expect_err("refused");
        assert!(matches!(&refusal, Refusal::FolderTaken(path) if path.starts_with(world.root.join(folder))));
        assert_eq!(refusal.answer().code, Some("ORN_INS_FOLDER_TAKEN"));
        assert!(world.is_bare(), "{folder}");
    }
}

#[test]
fn prc_5_2_case_12_nothing_outside_the_list_nor_of_a_later_version() {
    let world = World::installed("list");
    let calls = world.power.calls();
    for operation in [
        json!({ "kind": "apply-row", "row": "0.4.0" }),
        json!({ "kind": "apply-row", "row": "0.1.0" }),
        json!({ "kind": "return-row" }),
    ] {
        assert_eq!(told(&world, &operation), refused("not-in-this-version"), "{operation}");
    }
    assert_eq!(
        told(&world, &json!({ "kind": "run", "command": "x" })),
        refused("invalid")
    );
    assert_eq!(world.power.calls(), calls);
    // Before the installation there is nothing to operate on.
    let empty = World::new("list-empty");
    let start = json!({ "kind": "service", "service": "ornis-ceyx", "action": "start" });
    assert_eq!(told(&empty, &start), refused("not-installed"));
}

#[test]
fn prc_2_5_case_4_and_case_22b_only_the_services_that_it_wrote_and_never_its_own() {
    let world = World::installed("services");
    let act = |service: &str, action: &str| {
        told(
            &world,
            &json!({ "kind": "service", "service": service, "action": action }),
        )
    };
    let phase = || world.manager.status(&ACCIPITER.service()).expect("known").phase;
    assert_eq!((act("ornis-accipiter", "start"), phase()), (done(), Phase::Running));
    assert_eq!((act("ornis-accipiter", "stop"), phase()), (done(), Phase::Stopped));
    assert_eq!((act("ornis-accipiter", "restart"), phase()), (done(), Phase::Running));
    assert_eq!((act("ornis-accipiter", "reload"), phase()), (done(), Phase::Running));
    assert_eq!(world.manager.reloaded(), [ACCIPITER.service()]);
    assert_eq!(act("ornis-accipiter-version", "start"), done());
    let calls = world.power.calls();
    for wrong in [
        "ornis-updater",
        "ornis-x",
        "ornis-ceyx",
        "sshd",
        "ornis-accipiter.service",
        "accipiter",
        "--now",
        "",
        "ornis-accipiter ornis-updater",
        "run-u1.service",
    ] {
        assert_eq!(act(wrong, "start"), refused("unknown"), "{wrong}");
    }
    assert_eq!(world.power.calls(), calls);
}

/// Case 40, the part of the updater: without the helper no leaf would be signed again.
#[test]
fn prc_5_2_case_40_the_issuing_helper_is_neither_started_stopped_nor_restarted_for_ornis() {
    let world = World::installed("helper");
    let phase = || world.manager.status(&Owner::IssuingHelper.service());
    let (before, calls) = (phase().expect("known"), world.power.calls());
    for action in ["start", "stop", "restart", "reload"] {
        let act = json!({ "kind": "service", "service": "ornis-issuing-helper", "action": action });
        assert_eq!(told(&world, &act), refused("unknown"), "{action}");
    }
    assert_eq!((phase(), world.power.calls()), (Ok(before), calls));
}

fn write(module: &str, secret: Value) -> Value {
    json!({ "kind": "write-secret", "module": module, "secret": secret })
}

#[test]
fn prc_5_7_case_22f_a_secret_goes_only_where_the_sheet_says() {
    let world = World::installed("secrets");
    let content = |key: &str| {
        let secrets = world.ground.secrets();
        let place = world.layout().secrets(ACCIPITER).join(key);
        secrets
            .get(&place)
            .map(|(owner, bytes)| (*owner, String::from_utf8(bytes.clone()).expect("text")))
    };
    let client = |issuer: &str| {
        write(
            "accipiter",
            json!({ "kind": "client", "issuer": issuer, "value": "of a client" }),
        )
    };
    assert_eq!(told(&world, &client("bundled")), done());
    let place = "identity.issuers.bundled.client_secret";
    assert_eq!(content(place), Some((ACCIPITER, "of a client".into())));
    let generated = |key: &str| write("accipiter", json!({ "kind": "generated", "key": key }));
    // Case 22i: a generated secret that exists is never replaced.
    let kept = content("keys.sessions");
    assert!(kept.is_some());
    assert_eq!(told(&world, &generated("keys.sessions")), refused("secret-exists"));
    assert_eq!(content("keys.sessions"), kept);
    let secrets = world.ground.secrets();
    for wrong in [
        client("../ornis"),
        client("a/b"),
        client(""),
        generated("server.tls.key"),
        generated("../../updater/installed.json"),
        generated("server.port"),
    ] {
        assert_eq!(told(&world, &wrong), refused("unknown"), "{wrong}");
    }
    assert_eq!(world.ground.secrets(), secrets);
    let empty = write(
        "accipiter",
        json!({ "kind": "client", "issuer": "bundled", "value": "" }),
    );
    assert_eq!(told(&world, &empty), refused("invalid"));
}

#[test]
fn sec_2_2_and_eng_1_15_no_secret_is_in_a_log_an_answer_an_error_nor_a_file_outside_its_place() {
    let world = World::installed("shown");
    let secret = "s3cr3t-of-the-test";
    let client = json!({ "kind": "client", "issuer": "bundled", "value": secret });
    let mut answers = vec![world.ask(&write("accipiter", client.clone())).to_string()];
    // Also in a message that is refused, whole or cut.
    answers.push(world.ask(&write("ceyx", client.clone())).to_string());
    let mut wrong = client;
    wrong["invented"] = json!(secret);
    answers.push(world.ask(&write("accipiter", wrong)).to_string());
    answers.push(world.ask_raw(format!("{{\"task\":\"{secret}").as_bytes()).to_string());
    let request = json!({ "version": 1, "task": TASK, "operation": write("accipiter", json!({ "kind": "client", "issuer": "b", "value": secret })) });
    answers.push(format!("{:?}", ornis_updater::parse(request.to_string().as_bytes())));
    let generated = world.ground.secrets()[&world.layout().secrets(ACCIPITER).join("keys.sessions")]
        .1
        .clone();
    let generated = String::from_utf8(generated).expect("text");
    let lines: Vec<String> = world.log.lines().iter().map(|line| line.written()).collect();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("write-secret") && line.contains(TASK)),
        "{lines:?}"
    );
    let kept = world
        .kept_files()
        .into_iter()
        .map(|name| world.kept(&name).expect("a file").to_string());
    for text in answers.into_iter().chain(lines).chain(kept) {
        assert!(!text.contains(secret) && !text.contains(&generated), "{text}");
    }
}

#[test]
fn prc_5_2_case_22e_the_folder_of_the_backups_is_a_plain_one_of_a_disk() {
    let world = World::installed("folder");
    let allow = |folder: &str| {
        told(
            &world,
            &json!({ "kind": "allow-folder", "folder": folder, "usage": "backups" }),
        )
    };
    // A whole path of Windows names its disk.
    let disk = if cfg!(windows) { "C:" } else { "" };
    let made = PathBuf::from(format!("{disk}/mnt/disk/ornis-backups"));
    assert_eq!(allow(&format!("{disk}/mnt/disk")), done());
    assert_eq!(world.manager.allowed()["backups"], made);
    assert_eq!(world.ground.inside(), [made]);
    let own = world.layout();
    let own = [own.data().to_owned(), own.secrets(ACCIPITER), own.programs_parent()];
    let own = own.map(|path| path.display().to_string());
    let around = world.root.display().to_string();
    let wrong = [
        "/",
        "",
        "mnt",
        "/etc",
        "/etc/x",
        "/var/lib",
        "/usr/share",
        "/proc/self/root",
        "/mnt/../etc",
        "/mnt/a\nb",
        &around,
    ];
    for wrong in wrong.into_iter().chain(own.iter().map(String::as_str)) {
        assert_eq!(allow(wrong), refused("folder-refused"), "{wrong}");
    }
    // One that is a link, or is reached through one, which only opening it tells.
    world.ground.take(format!("{disk}/mnt/link"));
    let linked = format!("{disk}/mnt/link/x");
    let answer = world.ask(&json!({ "kind": "allow-folder", "folder": linked, "usage": "seals" }));
    assert_eq!(answer["code"], "ORN_PRC_FOLDER_REFUSED");
    assert_eq!(world.manager.allowed().len(), 1);
}

/// A folder that `ornis` used has its permission again, and in the place of a disk that is out nothing is made (BKP-1.7).
#[test]
fn prc_5_2_and_bkp_1_7_a_folder_that_was_used_is_allowed_again_and_never_made() {
    let world = World::installed("again");
    let disk = if cfg!(windows) { "C:" } else { "" };
    let ask = |folder: &str, usage: &str| {
        let operation = json!({ "kind": "allow-folder", "folder": format!("{disk}{folder}"), "usage": usage });
        told(&world, &operation)
    };
    for usage in ["backups", "seals"] {
        let again = format!("{usage}-again");
        let before = (world.manager.allowed(), world.ground.inside());
        assert_eq!(ask("/mnt/disk", &again), refused("folder-refused"), "{usage}");
        assert_eq!(
            (world.manager.allowed(), world.ground.inside()),
            before,
            "nothing is made"
        );
        assert_eq!(ask("/mnt/disk", usage), done());
        assert_eq!(ask("/mnt/other", usage), done());
        assert_eq!(ask("/mnt/disk", &again), done());
        let place = PathBuf::from(format!("{disk}/mnt/disk/ornis-{usage}"));
        assert_eq!(world.manager.allowed()[usage], place);
    }
}

/// Operation 8 only to read, for a restore (BKP-5.1).
#[test]
fn prc_5_2_case_29d_another_folder_is_only_read_and_the_one_in_use_keeps_its_permission() {
    let world = World::installed("only-read");
    let disk = if cfg!(windows) { "C:" } else { "" };
    let ask = |folder: &str, usage: &str| {
        let operation = json!({ "kind": "allow-folder", "folder": format!("{disk}{folder}"), "usage": usage });
        told(&world, &operation)
    };
    assert_eq!(ask("/mnt/disk", "backups"), done());
    let (in_use, made) = (world.manager.allowed(), world.ground.inside());
    assert_eq!(ask("/mnt/other", "read-backups"), refused("folder-without-backups"));
    assert!(world.ground.readable().is_empty());
    // A disk where nobody would make a backup serves to read one.
    for (folder, unfit) in [
        ("/mnt/other", None),
        ("/mnt/exfat", Some(Unfit::NoOwners)),
        ("/mnt/desktop", Some(Unfit::NotMountedAtStart)),
    ] {
        let folder_there = format!("{disk}{folder}");
        world.ground.put_backups(&folder_there);
        if let Some(unfit) = unfit {
            world.ground.unfit(&folder_there, unfit);
        }
        assert_eq!(ask(folder, "read-backups"), done(), "{folder}");
        assert!(
            world
                .ground
                .readable()
                .contains(&PathBuf::from(folder_there).join("ornis-backups"))
        );
    }
    let own = world.layout().secrets(ACCIPITER).display().to_string();
    for wrong in ["/etc", "/mnt/../etc", "mnt", &own] {
        let operation = json!({ "kind": "allow-folder", "folder": wrong, "usage": "read-backups" });
        assert_eq!(told(&world, &operation), refused("folder-refused"), "{wrong}");
    }
    assert_eq!((world.manager.allowed(), world.ground.inside()), (in_use, made));
}

/// The rule alone, against the ground in memory: the real disks are in `ornis-services`.
#[test]
fn prc_5_2_cases_22k_22l_and_22m_the_answer_says_which_disk_does_not_serve() {
    let world = World::installed("disks");
    let disk = if cfg!(windows) { "C:" } else { "" };
    let ask = |folder: &str, usage: &str| {
        let answer = world.ask(&json!({ "kind": "allow-folder", "folder": format!("{disk}{folder}"), "usage": usage }));
        let said = |name: &str| answer[name].as_str().unwrap_or("none").to_owned();
        (said("reason"), said("code"), answer["keeps_owners"].clone())
    };
    let no = |reason: &str| (reason.to_owned(), "ORN_PRC_FOLDER_REFUSED".to_owned(), Value::Null);
    let made = |keeps_owners: bool| ("none".to_owned(), "none".to_owned(), json!(keeps_owners));
    for (folder, unfit) in [
        ("/mnt/exfat", Unfit::NoOwners),
        ("/mnt/fat32", Unfit::Fat32),
        ("/mnt/desktop", Unfit::NotMountedAtStart),
    ] {
        world.ground.unfit(format!("{disk}{folder}"), unfit);
    }
    assert_eq!(ask("/mnt/exfat", "seals"), no("folder-no-owners"));
    for usage in ["backups", "seals"] {
        assert_eq!(ask("/mnt/fat32", usage), no("folder-fat32"));
        assert_eq!(ask("/mnt/desktop", usage), no("folder-not-mounted-at-start"));
    }
    assert!(world.ground.inside().is_empty() && world.manager.allowed().is_empty());
    assert_eq!(ask("/mnt/exfat", "backups"), made(false));
    assert_eq!(ask("/mnt/other", "backups"), made(true));
}

#[test]
fn prc_5_2_case_22g_another_spelling_of_a_closed_folder_and_one_of_ornis_are_refused() {
    let world = World::installed("spelling");
    let disk = if cfg!(windows) { "C:" } else { "" };
    let allow = |folder: &str| {
        let operation = json!({ "kind": "allow-folder", "folder": format!("{disk}{folder}"), "usage": "backups" });
        told(&world, &operation)
    };
    let secrets = world.layout().secrets(ACCIPITER);
    world.ground.spell(format!("{disk}/mnt/SECRET~1"), secrets);
    assert_eq!(allow("/mnt/SECRET~1"), refused("folder-refused"));
    assert_eq!(allow("/mnt/disk"), done());
    for of_ornis in ["/mnt/disk/ornis-backups", "/mnt/disk/ornis-backups/inside"] {
        assert_eq!(allow(of_ornis), refused("folder-refused"), "{of_ornis}");
    }
    assert_eq!(world.ground.inside().len(), 1);
}

#[test]
fn prc_5_2_case_22g_on_windows_only_the_letter_of_a_disk_begins_a_folder() {
    for right in [r"C:\", r"d:\Backups", "E:/a/b"] {
        assert!(is_in_a_disk(right), "{right}");
    }
    for wrong in [
        r"\\?\C:\Windows",
        r"\\.\C:\Windows",
        r"\\server\share",
        r"\\localhost\C$\Windows",
        r"\\.\pipe\x",
        "//server/share",
        r"\??\C:\x",
        r"C:x",
        r"C:",
        r"\x",
        r"C:\x:stream",
        r"CC:\x",
        "",
    ] {
        assert!(!is_in_a_disk(wrong), "{wrong}");
    }
}

#[test]
fn prc_5_2_case_22e_the_names_of_windows_are_compared_without_their_case() {
    if cfg!(unix) {
        // `C:` is no absolute path there: the comparison is tried with the paths of this system.
        let layout = Layout::windows(Path::new("/Program Files"), Path::new("/ProgramData"));
        let system = ["/Windows", "/Program Files"].map(PathBuf::from);
        for wrong in [
            "/",
            "/windows",
            "/WINDOWS/Temp",
            "/PROGRAMDATA/ornis",
            "/program files/x",
        ] {
            assert!(!may_be_chosen(Path::new(wrong), &layout, &system), "{wrong}");
        }
        assert!(may_be_chosen(Path::new("/Users/a/Backups"), &layout, &system));
    } else {
        let layout = Layout::windows(Path::new(r"C:\Program Files"), Path::new(r"C:\ProgramData"));
        let system = [r"C:\Windows", r"C:\Program Files"].map(PathBuf::from);
        for wrong in [
            r"C:\",
            r"c:\windows",
            r"C:\WINDOWS\Temp",
            r"C:\programdata\Ornis",
            r"\x",
            r"C:x",
        ] {
            assert!(!may_be_chosen(Path::new(wrong), &layout, &system), "{wrong}");
        }
        assert!(may_be_chosen(Path::new(r"C:\Users\a\Backups"), &layout, &system));
        assert!(may_be_chosen(Path::new(r"D:\"), &layout, &system));
    }
}

#[test]
fn prc_7_8_a_held_service_is_opened_only_behind_the_firewall_and_closed_to_others_until_the_hold_ends() {
    let world = World::installed("open");
    let open = |services: &[&str]| told(&world, &json!({ "kind": "open-for-ornis", "services": services }));
    let closed = || closed_of(&world);
    world.hold(&["accipiter"]);
    assert_eq!(open(&["accipiter"]), done());
    let permission = world.kept(PERMISSION_FILE).expect("a permission");
    assert_eq!(
        (&permission["task"], &permission["services"]),
        (&json!(TASK), &json!(["accipiter"]))
    );
    assert_eq!(closed(), ["accipiter"]);
    // The end of the permission alone opens nothing to the others: the hold is still there.
    assert_eq!(open(&[]), done());
    assert_eq!(
        (world.kept(PERMISSION_FILE), closed()),
        (None, vec!["accipiter".to_owned()])
    );
    world.hold(&[]);
    assert_eq!((open(&[]), closed()), (done(), Vec::new()));
    for wrong in [&["ceyx"][..], &["accipiter", "ornis"], &["ornis-accipiter"]] {
        assert_eq!(open(wrong), refused("unknown"), "{wrong:?}");
    }
    assert_eq!(closed(), Vec::<String>::new());
}

#[test]
fn prc_7_8_when_the_firewall_fails_nothing_is_opened() {
    let world = World::installed("no-firewall");
    // The record of what will be made is the first call, and the firewall the second.
    for call in 0..3 {
        world.power.fault_at(call, ornis_services::SystemFault::Fail);
        let open = json!({ "kind": "open-for-ornis", "services": ["accipiter"] });
        assert_eq!(world.ask(&open)["outcome"], "failed", "{call}");
        assert_eq!(world.kept(PERMISSION_FILE), None, "{call}");
        world.power.start_again();
    }
}

/// Case 9b of the console, and the same question for every other operation: who may ask for it, and who is told
/// so before anything is done. One that is answered in another way was let in.
#[test]
fn prc_5_2_and_adm_8_1_case_9b_each_operation_is_only_of_who_it_is_for() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("contract/examples/request-1.json");
    let requests: Vec<Value> = serde_json::from_slice(&std::fs::read(path).expect("a file")).expect("JSON");
    let mut asked = BTreeSet::new();
    for (number, request) in requests.iter().enumerate() {
        let kind = request["operation"]["kind"].as_str().expect("a kind");
        asked.insert(kind);
        let (by_ornis, by_an_administrator) = match kind {
            "uninstall" | "record-signing-key" => (false, true),
            "restore-row" => (true, true),
            _ => (true, false),
        };
        for (caller, is_let_in) in [
            (CallerKind::Account, by_ornis),
            (CallerKind::Administrator, by_an_administrator),
        ] {
            let world = World::installed(&format!("caller-{number}-{is_let_in}"));
            let calls = world.power.calls();
            let answer = world.ask_raw_as(caller, request.to_string().as_bytes());
            let is_refused = answer["outcome"] == "refused" && answer["reason"] == "wrong-caller";
            assert_eq!(is_refused, !is_let_in, "{kind} by {caller:?}: {answer}");
            if !is_let_in {
                assert_eq!(world.power.calls(), calls, "{kind} by {caller:?}: nothing was done");
                assert!(world.kept(INSTALLED_FILE).is_some() && !world.is_bare());
            }
        }
    }
    assert_eq!(asked.len(), 12, "the operations of PRC-5.2: {asked:?}");
}

#[test]
fn prc_5_2_operation_5_and_adm_8_1_removes_everything_that_was_installed() {
    let world = World::installed("uninstall");
    assert_eq!(world.uninstall()["outcome"], "done");
    assert!(world.is_bare() && world.ground.folders().is_empty());
    assert_eq!(world.manager.status(&ServiceName::updater()), Err(SystemError::Unknown));
    // The row can be installed again.
    world.updater().install(task(), &FixedSource::new()).expect("installed");
}
