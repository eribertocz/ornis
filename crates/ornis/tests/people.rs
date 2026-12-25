//! The people of an installation: the changes of an administrator, the links and what an attacker tries
//! (ACS-3, ACS-4, ACS-6, IDP-4.5, IDP-4.11, IDP-8.5).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/people.rs"]
mod support;

use ornis::identity::{Asker, CODES_FILE, Codes, PeopleError, Progress};
use ornis_access::{Assignment, ConfirmedAction, Invited, Refused, Standing};
use ornis_clock::Clock;
use ornis_durable::{Disk, FileName, SimulatedDisk};
use ornis_findings::Code;
use ornis_identity::{IdentityProvider, ProviderError, ProviderFault, Secret, Voided};
use ornis_notices::{Addressee, Cause, Person, Role, Viewer};
use ornis_one_time_link::LinkError;
use ornis_record::{Action, Actor};
use std::sync::Arc;
use std::time::Duration;
use support::{ISSUER, Running, SOURCE, World, code_of, subject};

const MINUTE: Duration = Duration::from_secs(60);

/// The keys of the notices that an administrator sees.
fn notices(running: &Running) -> Vec<&'static str> {
    let viewer = Viewer {
        person: Person {
            issuer: ISSUER.to_owned(),
            subject: "ana".to_owned(),
        },
        roles: [Role::Administrator].into(),
    };
    let seen = running.board.seen_by(&viewer);
    seen.iter().map(|notice| notice.cause.key().identifier()).collect()
}

/// The whole way of an invited person (ACS-6.2, ACS-6.6, IDP-4.5).
#[test]
fn acs_6_2_acs_6_6_an_invited_person_enters_its_group_with_its_passkey() {
    let (world, mut running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena Paz", Assignment::Author);
    let elena = invitation.subject.as_str().to_owned();
    assert_eq!(running.person(&elena).user_name, "elena.paz");
    assert_eq!(
        world
            .provider
            .account(&invitation.subject)
            .expect("an answer")
            .expect("made")
            .groups,
        Vec::<String>::new()
    );

    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    let cookie = registering.cookie.expose().to_owned();
    let code = World::code(&registering);
    assert!(world.provider.use_code(&code));
    assert_eq!(world.scopes(&elena), None, "the code gives nothing in any module");
    assert_eq!(running.people.progress(&cookie), Ok(Progress::Waiting));
    world.provider.add_passkey(&invitation.subject).expect("its passkey");
    assert_eq!(running.people.progress(&cookie), Ok(Progress::Done));
    assert_eq!(world.scopes(&elena), Some(Assignment::Author.scopes_claim()));
    let (sessions, _) = world.provider.open(&invitation.subject);
    assert_eq!(sessions, 1, "it ends signed in");
    running.look();
    assert_eq!(world.provider.open(&invitation.subject).0, 1);
    // The link is done: nobody goes on with it.
    assert_eq!(
        running
            .people
            .use_link(invitation.link.expose(), SOURCE)
            .expect_err("used"),
        PeopleError::Link(LinkError::Used)
    );
    assert!(running.people.try_again(&cookie).is_err());
}

/// Cases 10b and 10d of `identity-provider.md`.
#[test]
fn idp_8_5_case_10b_case_10d_every_code_but_the_last_is_void() {
    let (world, mut running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena", Assignment::Reader);
    let person = &invitation.subject;
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    let cookie = registering.cookie.expose().to_owned();
    let first = World::code(&registering);
    world.clock.advance(MINUTE);
    let second = code_of(running.people.try_again(&cookie).expect("again").expose());
    assert!(!world.provider.use_code(&first), "the one before");
    // Left for six minutes: voided before its end, and "Try again" works in that browser and in no other.
    for _ in 0..12 {
        world.clock.advance(Duration::from_secs(30));
        running.look();
    }
    assert!(!world.provider.use_code(&second));
    assert!(running.people.try_again("0123456789abcdef0123456789abcdef").is_err());
    let third = code_of(running.people.try_again(&cookie).expect("again").expose());
    assert!(world.provider.use_code(&third));
    world.provider.add_passkey(person).expect("its passkey");
    assert_eq!(running.people.progress(&cookie), Ok(Progress::Done));

    // A code that was not used when the passkey exists, made with another browser of the same person.
    let link = running
        .people
        .registration_link(
            &running.confirmed("ana", ConfirmedAction::GiveRegistrationLink, person.as_str()),
            person,
        )
        .expect("a link");
    let registering = running.people.use_link(link.expose(), SOURCE).expect("used");
    let unused = World::code(&registering);
    running
        .people
        .deactivate(&Running::signed_in("ana"), person)
        .expect("deactivated");
    running
        .people
        .activate(&Running::signed_in("ana"), person)
        .expect("activated");
    assert!(
        !world.provider.use_code(&unused),
        "after it was deactivated and activated"
    );
}

/// Case 10e: `ornis` ended by force before it voids a code, and the clock put back.
#[test]
fn idp_8_5_case_10e_a_code_that_was_left_is_voided_at_the_next_start() {
    let (world, running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena", Assignment::Reader);
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    let code = World::code(&registering);
    drop(running);
    world.clock.advance(6 * MINUTE);
    world.clock.move_system_clock(world.clock.now() - 10 * MINUTE);
    let mut running = world.start();
    running.look();
    assert!(!world.provider.use_code(&code));

    // The clock right at the start, and put back later.
    let (world, running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena", Assignment::Reader);
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    let code = World::code(&registering);
    drop(running);
    world.clock.advance(6 * MINUTE);
    let mut running = world.start();
    running.look();
    world.clock.move_system_clock(world.clock.now() - 10 * MINUTE);
    running.look();
    assert!(!world.provider.use_code(&code));
}

/// Case 5o: a code used and no passkey made, by an invited person and by one with a role and a passkey.
#[test]
fn idp_4_5_case_5o_after_five_minutes_no_session_is_left() {
    let (world, mut running) = World::with(&["ana"], &[("leo", Assignment::Author)]);
    let leo = subject("leo");
    let asker = running.confirmed("ana", ConfirmedAction::GiveRegistrationLink, "leo");
    let link = running.people.registration_link(&asker, &leo).expect("a link");
    assert_eq!(
        world.scopes("leo"),
        Some(Assignment::Author.scopes_claim()),
        "not before it is used"
    );
    let registering = running.people.use_link(link.expose(), SOURCE).expect("used");
    assert_eq!((world.scopes("leo"), world.provider.open(&leo)), (None, (0, 0)));
    assert!(world.provider.use_code(&World::code(&registering)));
    world.clock.advance(4 * MINUTE);
    running.look();
    assert_eq!(world.provider.open(&leo).0, 1);
    world.clock.advance(MINUTE);
    running.look();
    assert_eq!(world.provider.open(&leo).0, 0);
    assert_eq!(world.scopes("leo"), None, "its link still works");
    assert_eq!(running.person("leo").role, Assignment::Author);
    // The link ends: it has another passkey, so its role is back.
    for _ in 0..24 {
        world.clock.advance(60 * MINUTE);
        running.look();
    }
    assert_eq!(world.scopes("leo"), Some(Assignment::Author.scopes_claim()));
    assert_eq!(world.provider.open(&leo), (0, 0));
}

/// Cases 5c of `access.md` and 5n of `identity-provider.md`: whoever has only the session of an administrator.
#[test]
fn acs_3_5_case_5c_idp_4_11_case_5n_a_stolen_session_confirms_nothing_and_leaves_no_passkey() {
    let (world, mut running) = World::with(&["ana", "leo"], &[]);
    let ana = subject("ana");
    let own = world.provider.passkeys(&ana).expect("its passkeys")[0]
        .identifier
        .clone();
    assert!(world.provider.sign_in(&ana, &own));
    let strange = world.provider.add_passkey(&ana).expect("the session is enough");
    assert!(world.provider.sign_in(&ana, &strange));
    let refused = running.confirmation("ana", ConfirmedAction::NameAdministrator, "ana");
    let refused = refused.expect_err("a passkey that nobody knows");
    assert_eq!(refused.code(), Some(Code::ConfirmationRequired));
    assert!(!world.provider.sign_in(&ana, &strange), "it is gone");
    assert_eq!(world.provider.open(&ana), (0, 0), "with every session");
    assert!(world.provider.told(&ana) > 0, "and the modules know");
    assert!(world.provider.sign_in(&ana, &own), "nobody is left outside");
    assert_eq!(world.scopes("ana"), Some(Assignment::Administrator.scopes_claim()));

    // One made on the page of the provider is found by the log within a minute, with its notice.
    let strange = world.provider.add_passkey(&ana).expect("a session");
    world.clock.advance(MINUTE);
    running.look();
    assert!(!world.provider.sign_in(&ana, &strange));
    assert!(notices(&running).contains(&"notice.passkey-removed"));
    let person = Person {
        issuer: ISSUER.to_owned(),
        subject: "ana".to_owned(),
    };
    let cause = Cause::PasskeyRemoved {
        person: person.clone(),
        name: "ana".to_owned(),
    };
    let viewer = Viewer {
        person: person.clone(),
        roles: [].into(),
    };
    assert_eq!(
        running.board.seen_by(&viewer).len(),
        2,
        "itself too, with that of its second passkey"
    );
    assert_eq!(cause.addressee(), Addressee::Role(Role::Administrator));
}

/// Two passkeys for one link: the link is void and both are gone (case 5n).
#[test]
fn idp_4_11_case_5n_two_passkeys_during_one_link_are_both_removed() {
    let (world, running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena", Assignment::Reader);
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    assert!(world.provider.use_code(&World::code(&registering)));
    let keys = [(); 2].map(|()| world.provider.add_passkey(&invitation.subject).expect("a passkey"));
    let cookie = registering.cookie.expose();
    assert_eq!(
        running.people.progress(cookie),
        Err(PeopleError::Link(LinkError::Expired))
    );
    for key in keys {
        assert!(!world.provider.sign_in(&invitation.subject, &key));
    }
    assert_eq!(world.provider.open(&invitation.subject), (0, 0));
    assert_eq!(world.scopes(invitation.subject.as_str()), None);
}

/// Cases 1, 4 and 5: what an administrator may not do, through the whole program.
#[test]
fn acs_3_1_acs_3_5_what_is_refused_changes_nothing() {
    let (world, running) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
    let (ana, leo) = (subject("ana"), subject("leo"));
    let (people, before) = (&running.people, running.people.people());
    let signed_in = Running::signed_in("ana");
    let required = |result: Result<(), PeopleError>| result.expect_err("refused").code();
    assert_eq!(
        required(people.change_role(&signed_in, &leo, Assignment::Administrator)),
        Some(Code::ConfirmationRequired)
    );
    assert_eq!(
        required(people.remove(&signed_in, &ana)),
        Some(Code::ConfirmationRequired)
    );
    let other = running.confirmed("ana", ConfirmedAction::RotateKeys, "leo");
    assert_eq!(
        required(people.change_role(&other, &leo, Assignment::Administrator)),
        Some(Code::ConfirmationRequired),
        "a confirmation of another action"
    );
    let to_remove = || running.confirmed("ana", ConfirmedAction::RemoveAdministrator, "ana");
    assert_eq!(
        required(people.remove(&to_remove(), &ana)),
        Some(Code::LastAdministrator)
    );
    assert_eq!(
        required(people.deactivate(&to_remove(), &ana)),
        Some(Code::LastAdministrator)
    );
    let lower = running.confirmed("ana", ConfirmedAction::LowerAdministrator, "ana");
    assert_eq!(
        required(people.change_role(&lower, &ana, Assignment::Reader)),
        Some(Code::LastAdministrator)
    );
    // Who is no administrator changes nothing, also with the name of one in its request.
    for asker in ["leo", "nobody"] {
        let asker = Asker::SignedIn(subject(asker));
        assert_eq!(people.deactivate(&asker, &leo), Err(PeopleError::NotAllowed));
        assert_eq!(
            people
                .invite(&asker, "x", None, Assignment::Reader)
                .expect_err("refused"),
            PeopleError::NotAllowed
        );
    }
    let invited = people.invite(&signed_in, "x", None, Assignment::Administrator);
    assert_eq!(invited.expect_err("refused"), PeopleError::Refused(Refused::Role));
    assert_eq!(people.people(), before);
    assert_eq!(world.scopes("ana"), Some(Assignment::Administrator.scopes_claim()));
}

/// Whoever has the session of an administrator waits for its next confirmation, and does something else with it.
#[test]
fn acs_3_5_a_confirmation_is_for_one_action_on_one_person_once() {
    let (_world, running) = World::with(&["ana"], &[("leo", Assignment::Author), ("mia", Assignment::Reader)]);
    let (leo, mia) = (subject("leo"), subject("mia"));
    let refused = |result: Result<(), PeopleError>| {
        assert_eq!(result.expect_err("refused").code(), Some(Code::ConfirmationRequired));
    };
    let name = running.confirmed("ana", ConfirmedAction::NameAdministrator, "leo");
    refused(running.people.change_role(&name, &mia, Assignment::Administrator));
    let named = running.people.change_role(&name, &leo, Assignment::Administrator);
    named.expect("what was confirmed");
    let lower = running.confirmed("ana", ConfirmedAction::LowerAdministrator, "leo");
    running
        .people
        .change_role(&lower, &leo, Assignment::Reader)
        .expect("lowered");
    refused(running.people.change_role(&name, &leo, Assignment::Administrator));
    let link = running.confirmed("ana", ConfirmedAction::GiveRegistrationLink, "leo");
    assert!(running.people.registration_link(&link, &mia).is_err());
    running
        .people
        .registration_link(&link, &leo)
        .expect("what was confirmed");
    assert!(running.people.registration_link(&link, &leo).is_err());
}

/// The administrator of a rescue that did not finish: a session gives nobody a new link to its role.
#[test]
fn acs_3_5_the_invitation_of_an_administrator_is_made_again_only_with_a_confirmation() {
    let (world, running) = World::with(&["ana"], &[]);
    let rescued = Invited {
        subject: subject("eva"),
        name: "Eva".to_owned(),
        user_name: "eva".to_owned(),
        mail: None,
        role: Assignment::Administrator,
    };
    let now = world.clock.now();
    let file = &running.people.shared().file;
    file.change(|people| people.add_administrator(rescued, now))
        .expect("kept")
        .expect("added");
    let again = running.people.invite_again(&Running::signed_in("ana"), &subject("eva"));
    assert_eq!(again.expect_err("refused").code(), Some(Code::ConfirmationRequired));
    let confirmed = running.confirmed("ana", ConfirmedAction::GiveRegistrationLink, "eva");
    running
        .people
        .invite_again(&confirmed, &subject("eva"))
        .expect("a link");
}

/// Case 11 of `console.md`: an administrator that was lowered, here outside `ornis`, changes nothing more.
#[test]
fn adm_1_4_idp_3_3_case_11_the_role_is_read_from_the_provider_before_each_change() {
    let (world, running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    let mia = subject("mia");
    world.provider.set_active(&subject("leo"), false).expect("outside");
    let leo = Running::signed_in("leo");
    assert_eq!(running.people.deactivate(&leo, &mia), Err(PeopleError::NotAllowed));
    world.provider.fail_at(1, ProviderFault::Dead);
    let unknown = running.people.deactivate(&Running::signed_in("ana"), &mia);
    assert_eq!(
        unknown,
        Err(PeopleError::Provider(ProviderError::Unreachable)),
        "it cannot ask"
    );
}

/// Case 19, through the whole program: whoever asked for the link is in the record.
#[test]
fn acs_6_5_case_19_an_administrator_who_registers_again_waits() {
    let (world, running) = World::with(&["ana", "leo"], &[]);
    let leo = subject("leo");
    let ask = |action| running.confirmed("ana", action, "leo");
    let link = running
        .people
        .registration_link(&ask(ConfirmedAction::GiveRegistrationLink), &leo)
        .expect("a link");
    let registering = running.people.use_link(link.expose(), SOURCE).expect("used");
    assert!(world.provider.use_code(&World::code(&registering)));
    world.provider.add_passkey(&leo).expect("its passkey");
    running.people.progress(registering.cookie.expose()).expect("seen");
    assert_eq!(world.scopes("leo"), None, "no role until another one confirms it");
    assert!(
        running
            .confirmation("leo", ConfirmedAction::NameAdministrator, "ana")
            .is_err()
    );
    let own = Asker::SignedIn(leo.clone());
    assert!(running.people.confirm_administrator(&own, &leo).is_err());
    running
        .people
        .confirm_administrator(&ask(ConfirmedAction::NameAdministrator), &leo)
        .expect("confirmed");
    assert_eq!(world.scopes("leo"), Some(Assignment::Administrator.scopes_claim()));
    let written = world.written();
    assert!(written.contains(
        r#""action":"person.registering","actor":{"issuer":"https://office-id.local:8443","subject":"ana"}"#
    ));
    assert!(
        written.contains(r#""action":"link.used","actor":{"issuer":"https://office-id.local:8443","subject":"leo"}"#)
    );
}

/// Case 18: one passkey of two.
#[test]
fn acs_6_4_case_18_a_lost_device_is_closed_and_the_other_one_works() {
    let (world, running) = World::with(&["ana"], &[("leo", Assignment::Author)]);
    let leo = subject("leo");
    let first = world.provider.passkeys(&leo).expect("its passkeys")[0]
        .identifier
        .clone();
    assert!(world.provider.sign_in(&leo, &first));
    let page = running.people.second_passkey(&leo).expect("its page");
    assert_eq!(page, format!("{ISSUER}/signup/add-passkey"));
    let second = world.provider.add_passkey(&leo).expect("its second passkey");
    world.clock.advance(MINUTE);
    let mut running = running;
    running.look();
    assert!(running.person("leo").knows(&second));
    let told = world.provider.told(&leo);
    let ana = Running::signed_in("ana");
    running.people.remove_passkey(&ana, &leo, &first).expect("removed");
    assert_eq!(world.provider.open(&leo), (0, 0));
    assert!(world.provider.told(&leo) > told, "each module hears it");
    assert!(!world.provider.sign_in(&leo, &first) && world.provider.sign_in(&leo, &second));
    assert_eq!(world.scopes("leo"), Some(Assignment::Author.scopes_claim()));
}

/// Case 17f: a pending invitation, a new one, and its end.
#[test]
fn acs_6_2_case_17f_a_new_invitation_voids_the_one_before() {
    let (world, running) = World::with(&["ana"], &[]);
    let (people, ana) = (&running.people, Running::signed_in("ana"));
    let first = running.invite("Elena", Assignment::Reader);
    let second = people.invite_again(&ana, &first.subject).expect("a new one");
    let error = people.use_link(first.link.expose(), SOURCE).expect_err("void");
    assert_eq!(error.code(), Some(Code::LinkExpired));
    let used = people.use_link(second.link.expose(), SOURCE).expect("used");
    let code = World::code(&used);
    people.cancel_invitation(&ana, &first.subject).expect("cancelled");
    assert!(!world.provider.use_code(&code));
    assert_eq!(world.provider.account(&first.subject), Ok(None));
    assert!(people.try_again(used.cookie.expose()).is_err());
    assert_eq!(
        people.cancel_invitation(&ana, &subject("ana")),
        Err(PeopleError::Refused(Refused::Person))
    );
}

/// Case 9e, and the page of the first administrator that opened: the notices, and a provider that is silent.
#[test]
fn acs_1_10_case_9e_a_change_outside_ornis_is_a_notice_and_nothing_is_corrected_alone() {
    let (world, mut running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    let mia = subject("mia");
    assert!(!notices(&running).contains(&"notice.roles-differ"));
    world.provider.change_outside(&mia, Some("ornis-administrator"), false);
    let day = Duration::from_secs(24 * 60 * 60);
    world.clock.advance(day);
    world.provider.fail_at(3, ProviderFault::Dead);
    running.look();
    assert!(!notices(&running).contains(&"notice.roles-differ"), "it could not ask");
    world.provider.repair();
    running.look();
    assert!(notices(&running).contains(&"notice.roles-differ"));
    let groups = |world: &World| world.provider.account(&mia).expect("an answer").expect("mia").groups;
    assert_eq!(groups(&world).len(), 2, "nothing changed");
    // A silent provider does not solve it.
    world.clock.advance(day);
    world.provider.fail_at(1, ProviderFault::Dead);
    running.look();
    assert!(notices(&running).contains(&"notice.roles-differ"));
    world.provider.repair();
    let asker = running.confirmed("ana", ConfirmedAction::NameAdministrator, "mia");
    running.people.correct(&asker, &mia).expect("corrected");
    assert_eq!(groups(&world), ["ornis-reader"]);
    running.watch.check_soon();
    running.look();
    assert!(!notices(&running).contains(&"notice.roles-differ"));
}

/// The people that administrators are asked about (ACS-3.3, ADM-5.1).
#[test]
fn acs_3_3_the_notices_of_the_administrators_come_and_go() {
    let (world, mut running) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
    assert!(notices(&running).contains(&"notice.second-administrator"));
    let asker = running.confirmed("ana", ConfirmedAction::NameAdministrator, "leo");
    running
        .people
        .change_role(&asker, &subject("leo"), Assignment::Administrator)
        .expect("named");
    running.look();
    assert!(!notices(&running).contains(&"notice.second-administrator"));
    assert_eq!(world.scopes("leo"), Some(Assignment::Administrator.scopes_claim()));
}

/// Every text that `ornis` writes, outside its secret folder, after a whole registration (ENG-1.15, IDP-8.4).
#[test]
fn idp_8_4_eng_1_15_no_link_code_or_cookie_is_written_outside_the_secret_folder() {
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
    assert_eq!(running.person(invitation.subject.as_str()).standing, Standing::Active);
}

/// Case 6: the record says who, whom, what was and what is, in their identities and never in a name.
#[test]
fn acs_3_7_acs_6_1_case_6_every_change_says_who_whom_the_old_and_the_new() {
    let (_world, running) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
    let leo = subject("leo");
    let name = running.confirmed("ana", ConfirmedAction::NameAdministrator, "leo");
    let named = running.people.change_role(&name, &leo, Assignment::Administrator);
    named.expect("named");
    let record = running.engine.record.lock().expect("no panic");
    let entries = record.read(1, 1_000).expect("readable");
    let entry = entries
        .iter()
        .rev()
        .find(|entry| entry.action.known() == Some(Action::RoleChanged))
        .expect("recorded");
    let person = |subject: &str| (ISSUER.to_owned(), subject.to_owned());
    let actor = match &entry.actor {
        Actor::Person { issuer, subject } => (issuer.clone(), subject.clone()),
        Actor::Program(_) => panic!("a person did it"),
    };
    assert_eq!(actor, person("ana"));
    let target = serde_json::to_value(&entry.target).expect("JSON");
    let expected = serde_json::json!({
        "issuer": ISSUER, "subject": "leo", "old": "reader", "new": "administrator", "outcome": "done",
    });
    assert_eq!(target, expected);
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
