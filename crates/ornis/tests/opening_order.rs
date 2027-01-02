//! Asking a running `ornis` to open the installation to other devices (NET-1.6, ACS-3.5).
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/people.rs"]
mod people;
mod support;

use ornis::identity::Authorized;
use ornis::opening::NotOpened;
use ornis::run::STOPPED;
use ornis_access::{ConfirmedAction, FreshSignIn};
use ornis_clock::Clock;
use ornis_durable::{Disk, FileName, SystemDisk};
use std::time::Duration;
use support::{Program, folders};

fn authorized(action: ConfirmedAction) -> Authorized {
    let (world, running) = people::World::with(&["ana"], &[]);
    let now = world.clock.now();
    let sign_in = FreshSignIn {
        issuer: people::ISSUER.to_owned(),
        subject: "ana".to_owned(),
        instant: Some(now),
        methods: Some(vec!["phr".to_owned()]),
    };
    let confirmed = running
        .people
        .confirm((action, None), &people::subject("ana"), &sign_in, now);
    let confirmed = confirmed.expect("confirmed");
    running.people.authorize(&confirmed, action).expect("authorized")
}

/// Ask for it, as the task that the console already told.
fn order(desk: &ornis::opening::Desk, action: ConfirmedAction) -> Result<(), ornis_access::ConfirmationRequired> {
    let task = ornis_random::TaskIdentifier::draw(&ornis_random::SystemRandomness).expect("random");
    desk.order(authorized(action), task, Box::new(|_| {}))
}

#[test]
fn net_1_6_and_acs_3_5_only_who_confirmed_this_very_action_opens_it() {
    let desk = ornis::opening::Desk::default();
    assert!(order(&desk, ConfirmedAction::Restore).is_err());
    assert_eq!(desk.last(), None);
    assert!(order(&desk, ConfirmedAction::OpenToDevices).is_ok());
    assert!(desk.openings().is_none(), "no program runs");
}

#[test]
fn net_1_6_a_running_program_ends_what_it_follows_tries_it_and_goes_on() {
    let program = Program::new();
    let folders = folders("opening-order", Some("language = \"en\"\n"));
    let desk = program.openings.clone();
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build().expect("a runtime");
    let stop = async {
        order(&desk, ConfirmedAction::OpenToDevices).expect("asked");
        while desk.last().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        // The next start follows the installation again.
        tokio::time::sleep(Duration::from_millis(300)).await;
    };
    let (code, _) = runtime.block_on(program.run(&folders, "en", stop));
    assert_eq!(code, STOPPED);
    // This computer has no office door.
    assert_eq!(desk.last(), Some(Err(NotOpened::Unreadable)));
    let started = Program::messages(&program);
    let started = started.iter().filter(|message| message.contains("started")).count();
    assert_eq!(started, 2);
}

#[test]
fn net_1_6_a_stop_in_the_same_moment_wins_and_what_was_asked_is_not_begun() {
    let program = Program::new();
    let folders = folders("opening-stopped", Some("language = \"en\"\n"));
    let desk = program.openings.clone();
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build().expect("a runtime");
    // It ends at once, and may not be asked again after that.
    let stop = async { order(&desk, ConfirmedAction::OpenToDevices).expect("asked") };
    let (code, _) = runtime.block_on(program.run(&folders, "en", stop));
    assert_eq!((code, desk.last()), (STOPPED, None));
    let started = program.messages();
    assert_eq!(started.iter().filter(|message| message.contains("started")).count(), 1);
}

/// The console of the run before may still start a service, which holds the lock and has no journal: what a person asked for waits for
/// the end of that, and does not end as failed because of it.
#[test]
fn adm_7_1_what_is_asked_for_while_the_lock_is_held_waits_for_it() {
    let program = Program::new();
    let folders = folders("opening-held", Some("language = \"en\"\n"));
    let desk = program.openings.clone();
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build().expect("a runtime");
    let stop = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let lock = FileName::new(ornis_task::LOCK_FILE).expect("a name");
        let held = SystemDisk::new(&folders.state).lock(&lock).expect("no failure");
        let held = held.expect("no task runs");
        order(&desk, ConfirmedAction::OpenToDevices).expect("asked");
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(desk.last(), None, "it waits");
        drop(held);
        while desk.last().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let (code, _) = runtime.block_on(program.run(&folders, "en", stop));
    // This computer has no office door, and that is the only reason.
    assert_eq!((code, desk.last()), (STOPPED, Some(Err(NotOpened::Unreadable))));
}

/// An order that the console was doing when the task was asked for, such as one of the people: it ends first, and no other one begins.
#[test]
fn adm_7_1_an_opening_begins_once_the_orders_of_the_console_ended() {
    let program = Program::new();
    let folders = folders("opening-orders", Some("language = \"en\"\n"));
    let desk = program.openings.clone();
    let mut runtime = tokio::runtime::Builder::new_current_thread();
    let runtime = runtime.enable_all().build().expect("a runtime");
    let stop = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let shown = program.shown.borrow().clone().expect("it runs");
        let going_on = shown.begin_order().expect("nothing waits");
        order(&desk, ConfirmedAction::OpenToDevices).expect("asked");
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(desk.last(), None, "it waits");
        assert!(shown.begin_order().is_none(), "no other one begins");
        drop(going_on);
        while desk.last().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let (code, _) = runtime.block_on(program.run(&folders, "en", stop));
    assert_eq!(code, STOPPED);
    assert!(desk.last().is_some(), "it began then");
}
