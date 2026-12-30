//! A power cut and a failure at every call of every operation with steps (PRC-5.5, PRC-5.8, PRC-7.8,
//! ARC-4.4): at the next start of the computer everything is whole, or nothing is there.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

mod support;

use ornis_local_call::CallerKind;
use ornis_module::ServiceName;
use ornis_services::{Phase, ServiceManager, SystemFault};
use ornis_updater::{INSTALLED_FILE, JOURNAL_FILE, PERMISSION_FILE, Refusal, Settling};
use serde_json::{Value, json};
use support::{FixedSource, Given, ROW, TASK, World, task, uninstallation};

const FAULTS: [SystemFault; 4] = [
    SystemFault::Fail,
    SystemFault::FailAfter,
    SystemFault::CutBefore,
    SystemFault::CutAfter,
];

/// Do `act` in a new world each time, with each fault at each call until none is reached, and then look
/// at the world with `check`.
fn at_every_call(test: &str, prepare: fn(&str) -> World, act: fn(&World), check: impl Fn(&World, &str)) {
    for (number, fault) in FAULTS.into_iter().enumerate() {
        for call in 0.. {
            assert!(call < 500, "it never ends");
            let world = prepare(&format!("{test}-{number}-{call}"));
            let before = world.power.calls();
            world.power.fault_at(call, fault);
            act(&world);
            if world.power.calls() - before <= call && !world.power.is_off() {
                break;
            }
            world.power.start_again();
            world.manager.start_again();
            check(&world, &format!("{fault:?} at the call {call}"));
        }
    }
}

/// Whether the next start of the computer goes on alone: the service of the updater is there with its
/// program, or its end was prepared and the service manager finishes it.
fn goes_on_alone(world: &World) -> bool {
    let own = ServiceName::updater();
    let is_there = world.manager.installed().iter().any(|service| service.name == own);
    is_there && (world.rows.current().is_some() || !world.rows.rows().is_empty() || world.manager.is_retired(&own))
}

/// Start the updater as the computer does, and once more: the second changes nothing.
fn start(world: &World, when: &str) {
    // What a firewall keeps only in memory is gone.
    world.network.firewall.start_again();
    for _ in 0..2 {
        let started = world.updater().start(&FixedSource::new());
        assert_eq!(started, Ok(()), "{when}");
        assert_eq!(world.kept(JOURNAL_FILE), None, "{when}");
    }
}

/// Everything of the row is there, or nothing at all.
fn is_whole_or_bare(world: &World, when: &str) -> bool {
    match world.kept(INSTALLED_FILE) {
        None => {
            assert!(
                world.is_bare(),
                "{when}: {:?} {:?}",
                world.kept_files(),
                world.ground.folders()
            );
            false
        }
        Some(installed) => {
            assert_eq!(installed["row"], ROW, "{when}");
            assert_eq!(world.rows.current().as_deref(), Some(ROW), "{when}");
            assert_eq!(world.ground.secrets().len(), 1, "{when}");
            assert_eq!(
                world.manager.installed().len(),
                World::installed(when).manager.installed().len()
            );
            true
        }
    }
}

fn install(world: &World) {
    let _may_fail = world.updater().install(task(), &FixedSource::new());
}

fn uninstall(world: &World) {
    let _may_fail = world.updater().answer(
        CallerKind::Administrator,
        uninstallation().as_bytes(),
        &mut Given::default(),
    );
}

#[test]
fn prc_5_8_case_17g_and_arc_2_3_the_installation_with_a_fault_at_every_call() {
    at_every_call("install", World::new, install, |world, when| {
        start(world, when);
        if !is_whole_or_bare(world, when) {
            // And it can be tried again.
            world.updater().install(task(), &FixedSource::new()).expect("installed");
            assert!(is_whole_or_bare(world, when));
        }
    });
}

#[test]
fn prc_5_5_an_installation_after_a_cut_needs_no_start_of_the_computer_in_between() {
    at_every_call("again", World::new, install, |world, when| {
        let installed = world.updater().install(task(), &FixedSource::new());
        let already = world.kept(INSTALLED_FILE).is_some();
        assert!(installed.is_ok() || already, "{when}: {installed:?}");
        assert!(is_whole_or_bare(world, when), "{when}");
    });
}

#[test]
fn prc_5_5_and_adm_8_1_the_uninstallation_with_a_fault_at_every_call_only_goes_forward() {
    at_every_call("uninstall", World::installed, uninstall, |world, when| {
        let began = world.kept(JOURNAL_FILE).is_some();
        assert!(world.is_bare() || goes_on_alone(world), "{when}: nobody ends it");
        start(world, when);
        let whole = is_whole_or_bare(world, when);
        assert!(!(began && whole), "{when}: what began ends");
    });
}

#[test]
fn prc_5_5_a_second_fault_while_it_is_settled_leaves_it_for_the_next_start() {
    for first in (0..60).step_by(7) {
        for second in 0..25 {
            let world = World::new(&format!("two-{first}-{second}"));
            world.power.fault_at(first, SystemFault::CutAfter);
            install(&world);
            world.power.start_again();
            world.power.fault_at(second, SystemFault::CutBefore);
            let _cut_or_done = world.updater().start(&FixedSource::new());
            world.power.start_again();
            let when = format!("{first} and {second}");
            start(&world, &when);
            is_whole_or_bare(&world, &when);
        }
    }
}

#[test]
fn prc_7_8_case_17e_a_cut_at_every_call_never_leaves_a_held_service_open() {
    fn held(test: &str) -> World {
        let world = World::installed(test);
        world.hold(&["accipiter"]);
        world
    }
    fn open(world: &World) {
        let _may_fail = world.ask(&json!({ "kind": "open-for-ornis", "services": ["accipiter"] }));
    }
    at_every_call("open", held, open, |world, when| {
        // Whenever the permission is there, the firewall is already closed.
        if world.kept(PERMISSION_FILE).is_some() {
            assert_eq!(world.network.arrives(9443), Some(false), "{when}");
        }
        start(world, when);
        assert_eq!(world.kept(PERMISSION_FILE), None, "{when}: held again");
        // The task ended, and the power was cut before `ornis` said so: every device arrives.
        world.hold(&[]);
        start(world, when);
        assert_ne!(world.network.arrives(9443), Some(false), "{when}");
    });
}

#[test]
fn prc_7_8_case_17e_a_hold_that_cannot_be_read_keeps_the_service_closed() {
    let world = World::installed("unreadable");
    world.hold(&["accipiter"]);
    world.ask(&json!({ "kind": "open-for-ornis", "services": ["accipiter"] }));
    let hold = world.layout().state(ornis_module::Owner::Ornis).join("hold.json");
    for damaged in ["", "{", "{\"version\":2}"] {
        std::fs::write(&hold, damaged).expect("written");
        start(&world, damaged);
        assert_eq!(world.network.arrives(9443), Some(false), "{damaged}");
    }
}

#[test]
fn prc_5_5_case_3e_nothing_is_answered_until_it_is_settled_and_then_the_services_start() {
    let world = World::installed("minute");
    // A cut in the middle of the end of an installation: the commit is there, the file is not.
    let world_of_the_cut = World::new("minute-cut");
    let calls = world.power.calls();
    world_of_the_cut.power.fault_at(calls - 3, SystemFault::CutBefore);
    install(&world_of_the_cut);
    world_of_the_cut.power.start_again();
    let world = world_of_the_cut;
    assert_eq!(world.kept(JOURNAL_FILE).expect("a journal")["committed"], true);
    let settling = Settling::new(world.updater());
    // The disk refuses the first try.
    world.power.fault_at(1, SystemFault::Fail);
    assert!(!settling.try_to_start(&FixedSource::new(), true));
    assert!(!settling.is_uninstalled());
    assert_eq!(phase(&world, "ornis-accipiter"), Phase::Stopped);
    assert!(settling.try_to_start(&FixedSource::new(), true));
    assert_eq!(phase(&world, "ornis-accipiter"), Phase::Running);
    let outcomes: Vec<String> = world.log.lines().iter().map(|line| line.message.clone()).collect();
    assert!(
        outcomes.iter().any(|line| line.starts_with("operation settle: kept, ")),
        "{outcomes:?}"
    );
}

#[test]
fn prc_5_5_a_start_without_an_operation_starts_no_service_that_a_person_stopped() {
    let world = World::installed("stopped");
    let settling = Settling::new(world.updater());
    assert!(settling.try_to_start(&FixedSource::new(), true));
    for service in world.manager.installed() {
        let status = world.manager.status(&service.name).expect("known");
        assert_eq!(status.phase, Phase::Stopped, "{}", service.name);
    }
}

#[test]
fn prc_5_5_a_journal_that_this_version_does_not_know_is_left_as_it_is() {
    let world = World::installed("unknown-journal");
    let journal = json!({ "version": 1, "task": TASK, "operation": "invented", "from": null, "path": [], "row": null, "step": "verify", "committed": false });
    let name = ornis_durable::FileName::new(JOURNAL_FILE).expect("a name");
    ornis_durable::Disk::write(&world.disk, &name, journal.to_string().as_bytes()).expect("written");
    assert!(world.updater().start(&FixedSource::new()).is_err());
    assert_eq!(world.kept(JOURNAL_FILE), Some(journal));
    let answer: Value = world.uninstall();
    assert_ne!(answer["outcome"], "done");
    assert!(world.kept(INSTALLED_FILE).is_some());
}

/// The phase of the service `name`.
fn phase(world: &World, name: &str) -> Phase {
    let services = world.manager.installed();
    let service = services.iter().find(|service| service.name.as_str() == name);
    let name = &service.expect("a service").name;
    world.manager.status(name).expect("known").phase
}

#[test]
fn prc_5_5_an_uninstallation_that_fails_while_it_serves_is_ended_by_the_tries_of_every_minute() {
    for fault in [SystemFault::Fail, SystemFault::FailAfter] {
        for call in 0.. {
            let world = World::installed(&format!("serving-{fault:?}-{call}"));
            let settling = Settling::new(world.updater());
            assert!(settling.try_to_start(&FixedSource::new(), true));
            let before = world.power.calls();
            world.power.fault_at(call, fault);
            let _may_fail = settling.answer(
                CallerKind::Administrator,
                uninstallation().as_bytes(),
                &mut Given::default(),
            );
            let was_reached = world.power.calls() - before > call;
            let began = world.kept(INSTALLED_FILE).is_none() || world.kept(JOURNAL_FILE).is_some();
            assert!(settling.try_to_start(&FixedSource::new(), true), "{fault:?} {call}");
            assert_eq!(world.is_bare(), began, "{fault:?} at the call {call}");
            assert_eq!(settling.is_uninstalled(), began, "{fault:?} at the call {call}");
            if !was_reached {
                break;
            }
        }
    }
}

#[test]
fn prc_5_5_a_service_that_does_not_start_keeps_no_other_from_it_and_is_tried_again() {
    let world = World::new("starts");
    let calls = World::installed("starts-calls").power.calls();
    world.power.fault_at(calls - 3, SystemFault::CutBefore);
    install(&world);
    world.power.start_again();
    let settling = Settling::new(world.updater());
    // The calls of a try that ends: the first start of a service is the call after the mark.
    let probe = World::new("starts-probe");
    probe.power.fault_at(calls - 3, SystemFault::CutBefore);
    install(&probe);
    probe.power.start_again();
    let before = probe.power.calls();
    probe.updater().start(&FixedSource::new()).expect("settled");
    let first_start = probe.power.calls() - before;
    world.power.fault_at(first_start, SystemFault::Fail);
    assert!(!settling.try_to_start(&FixedSource::new(), true));
    let phases = |world: &World| ["ornis-accipiter", "ornis-menura"].map(|name| phase(world, name));
    let after_the_first = phases(&world);
    assert_eq!(
        after_the_first.iter().filter(|phase| **phase == Phase::Running).count(),
        1,
        "{after_the_first:?}"
    );
    assert!(settling.try_to_start(&FixedSource::new(), true));
    assert_eq!(phases(&world), [Phase::Running; 2]);
}

#[test]
fn prc_5_4_a_name_of_a_person_stops_the_installation_before_anything_is_made() {
    for name in ["ornis", "ornis-accipiter"] {
        let world = World::new(&format!("person-{name}"));
        let installed = World::installed("person-names").manager.installed();
        let service = installed.iter().find(|service| service.name.as_str() == name);
        world.manager.take(service.expect("a service").name.clone());
        for _ in 0..2 {
            let refused = world.updater().install(task(), &FixedSource::new());
            assert!(refused.is_err(), "{name}");
            assert!(world.is_bare(), "{name}: {:?}", world.kept_files());
        }
    }
}

#[test]
fn prc_5_9_case_19g_what_was_there_is_never_deleted() {
    for folder in ["etc/ornis", "var/lib/ornis", "opt/ornis"] {
        let world = World::new(&format!("filled-{}", folder.replace('/', "-")));
        world.ground.fill(world.root.join(folder));
        let refused = world.updater().install(task(), &FixedSource::new());
        assert_eq!(refused, Err(Refusal::FolderTaken(world.root.join(folder))));
        assert_eq!(world.ground.filled(), [world.root.join(folder)]);
        assert!(world.is_bare(), "{folder}");
    }
}

#[test]
fn prc_7_8_a_permission_counts_only_once_the_updater_has_settled() {
    let world = World::installed("settled");
    assert!(!world.manager.is_settled());
    // The disk keeps the permission of before the cut: the updater cannot delete it.
    world.power.fault_at(1, SystemFault::Fail);
    assert!(world.updater().start(&FixedSource::new()).is_err());
    assert!(!world.manager.is_settled());
    start(&world, "settled");
    assert!(world.manager.is_settled());
}
