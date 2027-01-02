//! Restoring a backup on a computer without an installation (BKP-5.4, BKP-5.6, BKP-5.7).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::backup::Kind;
use ornis::network::{Change, NAMES_FILE, NamesAssistant};
use ornis::restore::{NotRestored, WaitsFor};
use ornis_access::{Assignment, Taken};
use ornis_names::{Interface, InterfaceKind, SimulatedInterfaces};
use ornis_notices::Cause;
use ornis_record::{Action, Outcome};
use std::sync::Arc;
use std::time::Duration;
use support::restoring::locked;
use support::rotating::backups::{DAY, put, read};
use support::{Running, World, subject};

/// A computer that has nothing yet but the programs, with the backup of `world` on its disk and this other state.
fn empty(world: &World) {
    *locked(&world.folders.is_over) = false;
    world.folders.clear();
    world.rotating.provider.import(&support::nobody());
    let state = &world.rotating.computer.state;
    let kept = world.rotating.computer.kept();
    support::restoring::empty_disk(state);
    put(state, "run.lock", b"");
    // The folder where the person put the file is the one that it chose.
    let kept = serde_json::json!({ "version": 1, "folder": kept["folder"], "backups": [], "tested": null, "offered": null, "paused": [] });
    put(state, "backups.json", kept.to_string().as_bytes());
    support::restoring::empty_disk(&world.configuration);
}

#[test]
fn bkp_5_4_and_bkp_5_7_case_9_case_12_case_20_and_case_32_a_new_computer_opens_nothing_before_the_list_is_confirmed() {
    let world = World::new("new-computer");
    world.add("leo", Assignment::Author);
    let running = world.start();
    running.back_up();
    world.rotating.computer.clock.advance(DAY);
    let tuesday = running.back_up();
    let (entries, held) = (running.entries(), world.rotating.held());
    let configuration = read(&world.configuration, "ornis.toml").expect("a configuration");
    world.rotating.computer.clock.advance(DAY);
    let sheet = world.sheet();
    empty(&world);
    let running = world.start();
    assert_eq!(running.entries(), []);
    let waits = running.restore(&tuesday, sheet).expect_err("it waits");
    assert!(matches!(waits, NotRestored::Waits(_)), "{waits:?}\n{}", world.story());
    let NotRestored::Waits(waits) = waits else { return };
    assert!(matches!(*waits, WaitsFor::People(_)), "{waits:?}");
    let WaitsFor::People(people) = *waits else { return };
    assert_eq!(people.person(&subject("leo")).expect("listed").role, Assignment::Author);
    assert!(!world.rotating.computer.stopped().is_empty() && world.state("hold.json").is_some());
    assert_eq!(world.rotating.host.setting("HOST").as_deref(), Some("127.0.0.1"));
    assert!(
        matches!(running.go_on(), Some(Err(NotRestored::Waits(_)))),
        "time alone opens nothing"
    );
    running.confirm_people().expect("asked").expect("restored");
    running.is_open(&world, "confirmed");
    // The same audit chain, with every service and passkey of the backup, and its one authority (case 9).
    let now = running.entries();
    assert!(
        entries.len() > 1,
        "the backup of Tuesday has the one of Monday in its record"
    );
    assert_eq!(now[..entries.len() - 1], entries[..entries.len() - 1]);
    let last = now.last().expect("an entry");
    assert_eq!(last.action.known(), Some(Action::Restore));
    assert_eq!(last.target.known.outcome(), Some(Outcome::Done));
    assert_eq!(world.written(), "of the first day");
    let people = running.everybody();
    let eva = people.person(&subject("eva")).expect("restored");
    assert!(
        world
            .rotating
            .provider
            .sign_in(&subject("eva"), &eva.passkeys[0].identifier)
    );
    assert_eq!(world.rotating.held().authority, held.authority);
    let kept = running.backups.doors.kept.now();
    assert!(
        kept.backups.iter().all(|backup| backup.kind == Kind::Backup),
        "there was nothing to archive"
    );
    // The address is the same one, without a question.
    assert_eq!(read(&world.configuration, "ornis.toml"), Some(configuration));
}

#[test]
fn net_2_6_4_the_address_that_was_shown_moves_with_the_backup_and_the_notice_comes_on_the_new_computer() {
    let world = World::new("new-address");
    let shown = br#"{"version":1,"address":"192.168.1.20"}"#;
    put(&world.rotating.computer.state, NAMES_FILE, shown);
    let monday = world.start().back_up();
    let sheet = world.sheet();
    empty(&world);
    assert_eq!(world.state(NAMES_FILE), None);
    let running = world.start();
    let waits = running.restore(&monday, sheet);
    assert!(matches!(waits, Err(NotRestored::Waits(_))), "{waits:?}");
    running.confirm_people().expect("asked").expect("restored");
    assert_eq!(world.state(NAMES_FILE).as_deref(), Some(shown.as_slice()));
    // The program that starts after the restore, on a computer with another address.
    let interfaces = SimulatedInterfaces::default();
    interfaces.set(vec![Interface {
        name: "eth0".into(),
        index: 2,
        kind: InterfaceKind::Physical,
        addresses: vec![std::net::Ipv4Addr::new(192, 168, 1, 77).into()],
        way_out: Some(100),
    }]);
    let computer = &world.rotating.computer;
    let clocks = (Arc::new(computer.clock.clone()), Arc::new(computer.clock.clone()));
    let state = Arc::new(computer.state.clone());
    let assistant = NamesAssistant::open(state, Arc::new(interfaces), (clocks.0, clocks.1)).expect("read");
    assert_eq!(assistant.look(), None, "not before the ten minutes");
    computer.clock.advance(Duration::from_secs(600));
    let address = "192.168.1.77".to_owned();
    assert_eq!(
        assistant.look(),
        Some(Change::Found(Cause::NamesAddressChanged { address }))
    );
}

#[test]
fn bkp_5_7_case_30_what_fails_on_a_new_computer_leaves_it_empty_and_it_begins_again() {
    let world = World::new("new-again");
    let monday = world.start().back_up();
    let sheet = world.sheet();
    empty(&world);
    let running = world.start();
    let commands = &world.rotating.computer;
    commands.computer().failing.insert("ornis-nucifraga-restore".into());
    let failed = running.restore(&monday, sheet.clone());
    assert!(matches!(failed, Err(NotRestored::Task(_))), "{failed:?}");
    assert_eq!(read(&world.configuration, "ornis.toml"), None);
    for file in ["people.json", "hold.json", "task.json"] {
        assert_eq!(world.state(file), None, "{file}");
    }
    assert!(world.folders.is_settled());
    assert!(world.folders.things().modules.values().all(String::is_empty));
    commands.computer().failing.clear();
    let running: Running = world.start();
    let waits = running.restore(&monday, sheet);
    assert!(
        matches!(waits, Err(NotRestored::Waits(_))),
        "{waits:?}\n{}",
        world.story()
    );
    running.confirm_people().expect("asked").expect("restored");
    assert_eq!(world.written(), "of the first day");
}

#[test]
fn bkp_5_12_case_32_a_record_that_does_not_go_on_from_the_one_of_the_backup_asks_for_the_list() {
    let world = World::new("another-record");
    let running = world.start();
    let monday = running.back_up();
    let entries = running.entries().len();
    // The record of this computer is another one: as many entries, and none of them is of the backup.
    let state = &world.rotating.computer.state;
    for file in ["record.jsonl", "record-head.json"] {
        let name = ornis_durable::FileName::new(file).expect("a name");
        ornis_durable::Disk::remove(state, &name).expect("removed");
    }
    world.rotating.computer.clock.advance(DAY);
    let running = world.start();
    let eva = ornis::identity::Asker::SignedIn(subject("eva"));
    for _ in 0..=entries {
        running.people().review_administrators(&eva).expect("an entry");
    }
    let waits = running.restore(&monday, world.sheet());
    assert!(
        matches!(&waits, Err(NotRestored::Waits(waits)) if matches!(**waits, WaitsFor::People(_))),
        "{waits:?}"
    );
    assert!(world.state("hold.json").is_some());
    running.confirm_people().expect("asked").expect("restored");
    running.is_open(&world, "confirmed");
}

/// The first backup of an installation may be older than the first entry of its record.
#[test]
fn bkp_5_12_a_backup_with_an_empty_record_asks_for_the_list_too() {
    let world = World::new("empty-record");
    let state = &world.rotating.computer.state;
    for file in ["record.jsonl", "record-head.json"] {
        let name = ornis_durable::FileName::new(file).expect("a name");
        ornis_durable::Disk::remove(state, &name).expect("removed");
    }
    let running = world.start();
    let monday = running.back_up();
    world.rotating.computer.clock.advance(DAY);
    let waits = running.restore(&monday, world.sheet());
    assert!(matches!(waits, Err(NotRestored::Waits(_))), "{waits:?}");
}

/// The administrator that the session created is in the record of the backup then: that is no knowledge of what came after it.
#[test]
fn bkp_5_12_case_36_after_a_cut_the_list_is_asked_again_also_when_an_administrator_was_created() {
    let world = World::new("created-and-cut");
    world.add("leo", Assignment::Author);
    let running = world.start();
    let taken = [(subject("eva"), Taken::Entry)];
    let people = running.people();
    let changed = people.shared().file.change(|people| people.take_again(&taken));
    changed.expect("written");
    let monday = running.back_up();
    let sheet = world.sheet();
    empty(&world);
    let running = world.start();
    let waits = |ended: Result<_, NotRestored>| match ended {
        Err(NotRestored::Waits(waits)) => *waits,
        other => unreachable!("{other:?}\n{}", world.story()),
    };
    assert!(matches!(waits(running.restore(&monday, sheet)), WaitsFor::People(_)));
    let asked = waits(running.confirm_people().expect("asked"));
    assert!(matches!(asked, WaitsFor::Administrator(_)), "{asked:?}");
    let created = running.restores.create_administrator("Noa").expect("asked");
    created.expect("a page");
    drop(running);
    world.start_again(true);
    let running = world.start();
    let asked = waits(running.restores.settle());
    assert!(matches!(asked, WaitsFor::People(_)), "{asked:?}");
    assert!(!world.rotating.computer.stopped().is_empty() && world.state("hold.json").is_some());
}
