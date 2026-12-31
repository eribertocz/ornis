//! The door of the page of a pause (NET-4.4, NET-4.7): one suite for every implementation, and what the one of the office door
//! writes for its program.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/backups.rs"]
mod support;

use ornis::pause::{NotShown, OfficePage, Page, Shown, SimulatedPage};
use ornis_clock::{Clock, FixedClock, FixedZone, Zone};
use ornis_module::ServiceName;
use ornis_random::TaskIdentifier;
use ornis_services::{Phase, ServiceManager};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use support::{NOW, World, commands, every_form, sheet};

fn task() -> TaskIdentifier {
    TaskIdentifier::parse("000102030405060708090a0b0c0d0e0f").expect("an identifier")
}

fn ceyx() -> ServiceName {
    "ornis-ceyx".to_owned().try_into().expect("a name")
}

/// The page of the office door of `world`, whose Ceyx is stopped and whose settings are `text`.
fn office_page(world: &World, text: &str) -> OfficePage {
    let layout = world.installation.layout();
    let own = layout.configuration(ornis_module::Owner::Ornis);
    for folder in [&own, layout.pause_page_settings().parent().expect("a folder")] {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    std::fs::write(own.join("ornis.toml"), text).expect("written");
    world.manager.stop(&ceyx()).expect("stopped");
    OfficePage {
        office: world.backups().doors.office,
        zone: Arc::new(FixedZone(Zone::utc())),
    }
}

const HERE: &str = "language = \"en\"\n[installation]\nname = \"tejidos\"\n";

fn settings_file(world: &World) -> PathBuf {
    world.installation.layout().pause_page_settings()
}

fn settings(world: &World) -> Value {
    serde_json::from_slice(&std::fs::read(settings_file(world)).expect("read")).expect("JSON")
}

fn maintenance() -> Shown {
    // One second after a whole minute.
    let until = FixedClock::at_unix_seconds(NOW).now() + Duration::from_secs(30 * 60 + 1);
    Shown::Maintenance { until }
}

/// What every implementation does.
fn suite(page: &dyn Page) {
    assert!(!page.is_shown());
    assert_eq!(page.hide(task()), Ok(()), "one that is not shown is no failure");
    for shown in [Shown::Paused, Shown::Paused, maintenance(), Shown::Paused] {
        assert_eq!(page.show(task(), shown), Ok(()));
        assert!(page.is_shown());
    }
    assert_eq!(page.hide(task()), Ok(()));
    assert!(!page.is_shown());
    assert_eq!(page.show(task(), maintenance()), Ok(()), "and again");
    assert!(page.is_shown());
}

#[test]
fn net_4_4_every_page_of_a_pause_is_shown_changed_and_ended() {
    suite(&SimulatedPage::default());
    let world = every_form("page-suite");
    suite(&office_page(&world, HERE));
}

#[test]
fn net_4_7_the_program_is_told_only_what_it_says_and_starts_again_only_for_something_new() {
    let world = every_form("page-settings");
    let page = office_page(&world, HERE);
    world.done();
    assert_eq!(page.show(task(), Shown::Paused), Ok(()));
    assert_eq!(world.done(), ["start ornis-ceyx-pause-page"]);
    let paused = json!({ "version": 1, "settings": {
        "ORNIS_PAUSE_CONSOLE": "tejidos-admin.local",
        "ORNIS_PAUSE_LANGUAGE": "en",
        "ORNIS_PAUSE_LISTEN": "127.0.0.1:443",
    }});
    assert_eq!(settings(&world), paused);
    assert_eq!(page.show(task(), Shown::Paused), Ok(()));
    assert!(world.done().is_empty(), "nothing is new");
    assert_eq!(page.show(task(), maintenance()), Ok(()));
    assert_eq!(world.done(), ["start ornis-ceyx-pause-page"]);
    let settings = settings(&world);
    let until = settings["settings"]["ORNIS_PAUSE_UNTIL"].as_str().expect("an hour");
    assert!(
        until.ends_with(":01") && until.len() == 5,
        "never before the end: {until}"
    );
    assert!(settings["settings"]["ORNIS_PAUSE_ZONE"].is_string());
    // Without its settings nobody starts it.
    assert_eq!(page.hide(task()), Ok(()));
    assert_eq!(world.done(), ["stop ornis-ceyx-pause-page"]);
    assert!(!settings_file(&world).exists());
}

#[test]
fn net_4_4_a_page_with_other_devices_and_an_own_address_listens_for_them_and_leads_to_its_console() {
    let world = every_form("page-address");
    let text = "language = \"es\"\n[installation]\nname = \"tejidos\"\ndevices = \"other_devices\"\n[address]\nkind = \
                \"domain\"\ndomain = \"bi.example.com\"\n";
    assert_eq!(office_page(&world, text).show(task(), Shown::Paused), Ok(()));
    let settings = &settings(&world)["settings"];
    assert_eq!(settings["ORNIS_PAUSE_LISTEN"], "0.0.0.0:443");
    assert_eq!(settings["ORNIS_PAUSE_CONSOLE"], "admin.bi.example.com");
    assert_eq!(settings["ORNIS_PAUSE_LANGUAGE"], "es");
}

#[test]
fn net_4_7_no_page_takes_the_port_of_ceyx_nor_one_without_an_address() {
    let world = every_form("page-busy");
    let page = office_page(&world, HERE);
    world.manager.start(&ceyx()).expect("started");
    assert_eq!(page.show(task(), Shown::Paused), Err(NotShown::Busy));
    let phase = world.manager.status(&ServiceName::pause_page()).expect("known").phase;
    assert_eq!(phase, Phase::Stopped);
    let world = every_form("page-unnamed");
    assert_eq!(
        office_page(&world, "").show(task(), Shown::Paused),
        Err(NotShown::NoPage)
    );
    // Without Ceyx there is nothing in whose name to answer.
    let world = World::new("page-alone", vec![sheet("accipiter", commands("running"))]);
    let page = OfficePage {
        office: world.backups().doors.office,
        zone: Arc::new(FixedZone(Zone::utc())),
    };
    assert_eq!(page.show(task(), Shown::Paused), Err(NotShown::NoPage));
    assert_eq!(page.hide(task()), Ok(()));
    assert!(!page.is_shown());
}
