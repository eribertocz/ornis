//! What is written of the links, the codes and the cookies of the people, and what a restore brings back (PRC-7.12, IDP-8).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/people.rs"]
mod support;

use ornis::identity::{CODES_FILE, Codes, PeopleError};
use ornis_access::{Assignment, ConfirmedAction, Standing};
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_identity::{IdentityProvider, Secret, Voided};
use ornis_one_time_link::LinkError;
use std::sync::Arc;
use support::{Running, SOURCE, World};

/// Every text that `ornis` writes, outside its secret folder, after a whole registration (ENG-1.15, IDP-8.4).
#[test]
fn idp_8_4_prc_7_12_case_17k_eng_1_15_no_link_code_or_cookie_is_written() {
    let (world, mut running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena", Assignment::Reader);
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    let code = World::code(&registering);
    let shown = format!("{invitation:?} {registering:?}");
    let written = world.written() + &shown;
    for secret in [invitation.link.expose(), registering.cookie.expose(), code.expose()] {
        assert!(!written.contains(secret));
    }
    world.provider.use_code(&code);
    world.provider.add_passkey(&invitation.subject).expect("its passkey");
    running.look();
    assert!(!(world.written() + &shown).contains(code.expose()));
    assert_eq!(world.provider.void_code(&code), Ok(Voided::NotTaken));
    // Another registration, and then the secret folder too: the code that was used is not there any more.
    let asker = running.confirmed(
        "ana",
        ConfirmedAction::GiveRegistrationLink,
        invitation.subject.as_str(),
    );
    let link = running
        .people
        .registration_link(&asker, &invitation.subject)
        .expect("a link");
    let again = running.people.use_link(link.expose(), SOURCE).expect("used");
    let secrets = [&invitation.link, &link, &registering.cookie, &again.cookie].map(|token| token.expose().to_owned());
    for disk in [&world.state, &world.secrets] {
        for (name, _) in disk.files().expect("readable") {
            let content = disk.read(&name).expect("readable").expect("a file");
            let content = String::from_utf8_lossy(&content).into_owned();
            let found = secrets.iter().any(|secret| content.contains(secret));
            assert!(!found && !content.contains(code.expose()), "{name:?}");
        }
    }
    assert!(world.provider.use_code(&World::code(&again)));
    world.provider.add_passkey(&invitation.subject).expect("its passkey");
    running.look();
    assert_eq!(running.person(invitation.subject.as_str()).standing, Standing::Active);
}

/// What `disk` has, in another one.
fn copy(disk: &SimulatedDisk) -> SimulatedDisk {
    let other = SimulatedDisk::new();
    for (name, _) in disk.files().expect("readable") {
        let content = disk.read(&name).expect("readable").expect("a file");
        other.write(&name, &content).expect("written");
    }
    other
}

/// Case 10f: a link that was used after the backup would be open again.
#[test]
fn idp_8_8_case_10f_a_restore_voids_every_link_and_code_of_before() {
    let (mut world, running) = World::with(&["ana"], &[]);
    let used = running.invite("Elena", Assignment::Reader);
    let backup = copy(&world.state);
    let first = running.people.use_link(used.link.expose(), SOURCE).expect("used");
    let code = World::code(&first);
    drop(running);
    // The state is that of before the use, and the secret folder has the code.
    (world.state, world.secrets) = (backup, copy(&world.secrets));
    let running = world.start();
    running.people.end_what_was_open().expect("ended");
    assert_eq!(
        running.people.use_link(used.link.expose(), SOURCE).expect_err("void"),
        PeopleError::Link(LinkError::Expired)
    );
    assert!(!world.provider.use_code(&code));
    // The invitation still waits, and offers a new link.
    let again = running.people.invite_again(&Running::signed_in("ana"), &used.subject);
    let again = again.expect("a new link");
    running.people.use_link(again.link.expose(), SOURCE).expect("used");
}

/// `login-codes.json` is a contract (ARC-2.5): the example is read, and what is written has its members.
#[test]
fn arc_2_5_idp_8_5_the_codes_are_written_as_the_schema_says() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../contract/login-codes-1.schema.json")).expect("JSON");
    let example = include_bytes!("../contract/examples/login-codes-1.json");
    let (disk, name) = (SimulatedDisk::new(), FileName::new(CODES_FILE).expect("a name"));
    disk.write(&name, example).expect("written");
    let mut codes = Codes::open(Arc::new(disk.clone())).expect("the example is read");
    let known = codes.all();
    assert_eq!(known.len(), 1);
    codes
        .add(&known[0].subject, &Secret::new("ANOTHR"), known[0].expires)
        .expect("kept");
    let written: serde_json::Value =
        serde_json::from_slice(&disk.read(&name).expect("readable").expect("a file")).expect("JSON");
    let members = |object: &serde_json::Value| {
        object
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(members(&written), members(&schema["properties"]));
    assert_eq!(
        members(&written["codes"][1]),
        members(&schema["properties"]["codes"]["items"]["properties"])
    );
    // One of another version is not read, and stays as it is.
    disk.write(&name, b"{\"version\":2,\"codes\":[]}").expect("written");
    assert!(Codes::open(Arc::new(disk)).is_err());
}
