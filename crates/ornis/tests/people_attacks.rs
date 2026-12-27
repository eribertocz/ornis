//! What somebody with a stolen session, a code that was used or a clock put back tries, and what is told of it
//! (IDP-4.11, IDP-8.2, IDP-8.5, ACS-1.10, ACS-3.1, ACS-3.5).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/people.rs"]
mod support;

use ornis::identity::{PeopleError, Progress};
use ornis_access::{Assignment, ConfirmedAction, Standing};
use ornis_clock::Clock;
use ornis_durable::Fault;
use ornis_findings::Code;
use ornis_identity::IdentityProvider;
use ornis_notices::{Person, Role, Viewer};
use ornis_one_time_link::LinkError;
use ornis_random::TaskIdentifier;
use ornis_record::{Action, Actor, NewEntry, Outcome, Target, TargetMember};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use support::{ISSUER, Running, SOURCE, World, code_of, every_scope, subject};

const MINUTE: Duration = Duration::from_secs(60);

/// How often each notice `key` that `name`, an administrator, sees happened.
fn told(running: &Running, name: &str, key: &str) -> u32 {
    let viewer = Viewer {
        person: Person {
            issuer: ISSUER.to_owned(),
            subject: name.to_owned(),
        },
        roles: BTreeSet::from([Role::Administrator]),
    };
    let seen = running.board.seen_by(&viewer);
    let found = seen.iter().find(|notice| notice.cause.key().identifier() == key);
    found.map_or(0, |notice| notice.count)
}

fn removed(running: &Running) -> u32 {
    told(running, "ana", "notice.passkey-removed")
}

/// The passkey that somebody with an open session of `name` makes without Ornis.
fn strange_passkey(world: &World, name: &str) -> String {
    let name = subject(name);
    let own = world.provider.passkeys(&name).expect("its passkeys")[0]
        .identifier
        .clone();
    assert!(world.provider.sign_in(&name, &own));
    world.provider.add_passkey(&name).expect("the session is enough")
}

/// Case 5u: only the person itself, with its passkey, opens the page of a second one.
#[test]
fn idp_4_11_case_5u_an_open_session_makes_no_passkey_that_is_known() {
    let (world, mut running) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
    let leo = subject("leo");
    // What another action, or another person, confirmed opens nothing.
    for (by, action, on) in [
        ("ana", ConfirmedAction::RotateKeys, "ana"),
        ("ana", ConfirmedAction::NameAdministrator, "leo"),
    ] {
        let confirmed = running.confirmation(by, action, on).expect("confirmed");
        let refused = running.people.second_passkey(&confirmed).expect_err("refused");
        assert_eq!(refused.code(), Some(Code::ConfirmationRequired));
    }
    let of_another = running.confirmation("ana", ConfirmedAction::AddPasskey, "leo");
    assert_eq!(
        of_another.expect_err("refused").code(),
        Some(Code::ConfirmationRequired)
    );
    let strange = strange_passkey(&world, "leo");
    running.look();
    assert!(!world.provider.sign_in(&leo, &strange), "nobody admitted it");
    // Whoever it is, for itself, once.
    let confirmed = running
        .confirmation("leo", ConfirmedAction::AddPasskey, "leo")
        .expect("confirmed");
    running.people.second_passkey(&confirmed).expect("its page");
    assert!(running.people.second_passkey(&confirmed).is_err());
    let own = world.provider.passkeys(&leo).expect("its passkeys")[0]
        .identifier
        .clone();
    assert!(world.provider.sign_in(&leo, &own));
    let second = world.provider.add_passkey(&leo).expect("its second");
    running.look();
    assert!(world.provider.sign_in(&leo, &second));
    assert!(world.written().contains(r#""action":"passkey.added""#));
}

/// Case 5v: whoever finds it, and whatever fails after it, it is told.
#[test]
fn idp_4_11_case_5v_an_unknown_passkey_is_told_whoever_finds_it() {
    let begin = || {
        let (world, mut running) = World::with(&["ana", "leo"], &[]);
        running.look();
        strange_passkey(&world, "leo");
        (world, running)
    };
    // The look of a minute.
    let (_world, mut running) = begin();
    running.look();
    assert_eq!(removed(&running), 1);
    // A confirmation of that person, and then a stop before any look.
    let (world, running) = begin();
    assert!(running.confirmation("leo", ConfirmedAction::RotateKeys, "leo").is_err());
    let board = running.board;
    let mut running = world.start();
    running.board = board;
    running.look();
    assert_eq!(removed(&running), 1);
    assert_eq!(told(&running, "leo", "notice.passkey-removed"), 1);
    // The daily check, when the log says nothing of it.
    let (world, mut running) = World::with(&["ana", "leo"], &[]);
    running.look();
    world.clock.move_system_clock(world.clock.now() - 4 * MINUTE);
    strange_passkey(&world, "leo");
    world.clock.move_system_clock(world.clock.now() + 8 * MINUTE);
    running.watch.check_soon();
    running.look();
    assert_eq!(removed(&running), 1);
    // "Try again", after another passkey came with the code of before.
    let (world, mut running) = World::with(&["ana"], &[]);
    running.look();
    let invitation = running.invite("Elena", Assignment::Reader);
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    assert!(world.provider.use_code(&World::code(&registering)));
    for _ in 0..2 {
        world.provider.add_passkey(&invitation.subject).expect("a passkey");
    }
    assert!(running.people.try_again(registering.cookie.expose()).is_err());
    running.look();
    assert_eq!(removed(&running), 1);
    // An administrator found out whose it was.
    let ana = Running::signed_in("ana");
    running
        .people
        .review_passkey(&ana, &invitation.subject)
        .expect("reviewed");
    running.look();
    assert_eq!(removed(&running), 0);
}

/// The change of the recovery key is a severe notice of every administrator until one of them reviews it (BKP-2.11).
#[test]
fn bkp_2_11_the_change_of_the_recovery_key_is_told_until_an_administrator_reviews_it() {
    let (world, mut running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    running.look();
    let entry = |item: &str, outcome| NewEntry {
        actor: Actor::ORNIS,
        action: Action::KeyRotated,
        target: Target::new().with(TargetMember::Item, item).with_outcome(outcome),
        task: TaskIdentifier::parse("000102030405060708090a0b0c0d0e0f").expect("an identifier"),
    };
    let record = |running: &Running, item, outcome| {
        let mut record = running.engine.record.lock().expect("no panic");
        record.append(&world.clock, entry(item, outcome)).expect("recorded");
    };
    let key = "notice.recovery-key-changed";
    record(&running, "keys", Outcome::Done);
    record(&running, "recovery-key", Outcome::Undone);
    running.look();
    assert_eq!(told(&running, "ana", key), 0);
    record(&running, "recovery-key", Outcome::Finished);
    running.look();
    assert_eq!((told(&running, "ana", key), told(&running, "leo", key)), (1, 1));
    assert!(running.people.review_recovery_key(&Running::signed_in("mia")).is_err());
    running.look();
    assert_eq!(told(&running, "ana", key), 1);
    running
        .people
        .review_recovery_key(&Running::signed_in("leo"))
        .expect("reviewed");
    running.look();
    assert_eq!((told(&running, "ana", key), told(&running, "leo", key)), (0, 0));
}

/// Case 9f: what cannot be corrected keeps the person out of its group and the notice open.
#[test]
fn acs_1_10_idp_4_9_case_9f_who_still_differs_is_in_no_group_until_the_provider_agrees() {
    type Outside = fn(&World, bool);
    let mark: Outside = |world, is_there| {
        let groups = world
            .provider
            .account(&subject("leo"))
            .expect("an answer")
            .expect("leo")
            .groups;
        world
            .provider
            .change_outside(&subject("leo"), groups.first().map(String::as_str), is_there);
    };
    let claim: Outside = |world, is_there| {
        let claim = is_there.then(|| "accipiter:admin".to_owned());
        world.provider.claim_outside(&subject("leo"), claim);
    };
    for outside in [mark, claim] {
        let (world, mut running) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
        let leo = subject("leo");
        outside(&world, true);
        running.watch.check_soon();
        running.look();
        let differs = |running: &Running| told(running, "ana", "notice.roles-differ");
        assert_eq!(differs(&running), 1, "nothing is corrected alone");
        let ana = Running::signed_in("ana");
        running
            .people
            .change_role(&ana, &leo, Assignment::Author)
            .expect("changed");
        let is_out = |world: &World| {
            world
                .provider
                .account(&leo)
                .expect("an answer")
                .expect("leo")
                .groups
                .is_empty()
        };
        assert!(is_out(&world));
        for _ in 0..3 {
            world.clock.advance(MINUTE);
            running.look();
            assert!(differs(&running) == 1 && is_out(&world));
        }
        let correct = running.confirmed("ana", ConfirmedAction::NameAdministrator, "leo");
        running.people.correct(&correct, &leo).expect("asked");
        running.watch.check_soon();
        running.look();
        assert!(differs(&running) == 1 && is_out(&world), "it still differs");
        // It never entered its group meanwhile, and nobody ends its sessions each minute.
        let told_before = world.provider.told(&leo);
        world.clock.advance(MINUTE);
        running.look();
        assert_eq!(world.provider.told(&leo), told_before);
        outside(&world, false);
        running.look();
        running.look();
        assert_eq!((differs(&running), is_out(&world)), (0, false));
        assert_eq!(running.person("leo").group(), Some(Assignment::Author));
    }
}

/// Case 10h: whoever used the first code has no session when the second one is given.
#[test]
fn idp_8_5_case_10h_a_session_of_the_code_before_never_has_the_role() {
    let (world, running) = World::with(&["ana"], &[]);
    let invitation = running.invite("Elena", Assignment::Author);
    let elena = &invitation.subject;
    let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
    assert!(world.provider.use_code(&World::code(&registering)), "by somebody else");
    assert_eq!(world.provider.open(elena).0, 1);
    let page = running.people.try_again(registering.cookie.expose()).expect("again");
    assert_eq!(world.provider.open(elena).0, 0);
    assert!(world.provider.use_code(&code_of(page.expose())));
    world.provider.add_passkey(elena).expect("its passkey");
    let cookie = registering.cookie.expose();
    assert_eq!(running.people.progress(cookie), Ok(Progress::Done));
    assert_eq!(world.provider.open(elena).0, 1, "only that of the person");
}

/// Case 10i, first part: the link is void, and all that it opened with it.
#[test]
fn idp_8_2_case_10i_a_clock_put_back_ends_the_code_and_the_registration_too() {
    for passed in [0, 3] {
        let (world, mut running) = World::with(&["ana"], &[("leo", Assignment::Author)]);
        let leo = subject("leo");
        let asker = running.confirmed("ana", ConfirmedAction::GiveRegistrationLink, "leo");
        let link = running.people.registration_link(&asker, &leo).expect("a link");
        let registering = running.people.use_link(link.expose(), SOURCE).expect("used");
        running.look();
        world.clock.advance(passed * MINUTE);
        world.clock.move_system_clock(world.clock.now() - 10 * MINUTE);
        running.look();
        assert!(!world.provider.use_code(&World::code(&registering)));
        assert!(world.provider.add_passkey(&leo).is_none(), "no session is left");
        let again = running.people.try_again(registering.cookie.expose());
        assert_eq!(again.expect_err("void"), PeopleError::Link(LinkError::Expired));
        let person = running.person("leo");
        assert_eq!((person.admission, person.standing), (None, Standing::Active));
    }
}

/// Case 10i, second part: a cut at every write between the passkey and the end of its link.
#[test]
fn idp_8_5_case_10i_who_already_registered_gets_no_other_code() {
    let mut cuts = 0;
    for call in 1.. {
        let (world, running) = World::with(&["ana"], &[]);
        let invitation = running.invite("Elena", Assignment::Author);
        let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
        assert!(world.provider.use_code(&World::code(&registering)));
        world.provider.add_passkey(&invitation.subject).expect("its passkey");
        world.state.fault_at(call, Fault::CutAfter(0));
        let progress = running.people.progress(registering.cookie.expose());
        drop(running);
        world.state.start_again();
        let mut running = world.start();
        let again = running.people.try_again(registering.cookie.expose());
        assert!(again.is_err(), "{call}: it has its passkey");
        running.look();
        let person = running.person(invitation.subject.as_str());
        assert_eq!(person.standing, Standing::Active, "{call}");
        assert_eq!(
            world.scopes(invitation.subject.as_str()),
            Some(every_scope(Assignment::Author))
        );
        if progress == Ok(Progress::Done) {
            break;
        }
        cuts += 1;
    }
    assert!(cuts > 5, "{cuts}");
}

/// Case 3b: whoever removed its own passkey in the provider is nobody to count on.
#[test]
fn acs_3_1_case_3b_the_others_are_asked_for_their_passkeys_first() {
    let (world, running) = World::with(&["ana", "leo"], &[]);
    let leo = subject("leo");
    let own = world.provider.passkeys(&leo).expect("its passkeys")[0]
        .identifier
        .clone();
    world.provider.remove_passkey(&leo, &own).expect("by itself");
    let ana = subject("ana");
    let lower = running.confirmed("ana", ConfirmedAction::LowerAdministrator, "ana");
    let refused = running.people.change_role(&lower, &ana, Assignment::Reader);
    assert_eq!(refused.expect_err("refused").code(), Some(Code::LastAdministrator));
    let remove = running.confirmed("ana", ConfirmedAction::RemoveAdministrator, "ana");
    let refused = running.people.deactivate(&remove, &ana);
    assert_eq!(refused.expect_err("refused").code(), Some(Code::LastAdministrator));
}

/// Case 18b.
#[test]
fn acs_3_5_case_18b_a_stolen_session_removes_no_passkey_of_an_administrator() {
    let (world, running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    let first = |name: &str| {
        world.provider.passkeys(&subject(name)).expect("its passkeys")[0]
            .identifier
            .clone()
    };
    let session = Running::signed_in("ana");
    let refused = running.people.remove_passkey(&session, &subject("leo"), &first("leo"));
    assert_eq!(refused.expect_err("refused").code(), Some(Code::ConfirmationRequired));
    let confirmed = running.confirmed("ana", ConfirmedAction::RemovePasskey, "leo");
    running
        .people
        .remove_passkey(&confirmed, &subject("leo"), &first("leo"))
        .expect("removed");
    running
        .people
        .remove_passkey(&session, &subject("mia"), &first("mia"))
        .expect("a Reader");
    running
        .people
        .deactivate(
            &running.confirmed("ana", ConfirmedAction::RemoveAdministrator, "leo"),
            &subject("leo"),
        )
        .expect("deactivated");
    let refused = running.people.activate(&session, &subject("leo"));
    assert_eq!(refused.expect_err("refused").code(), Some(Code::ConfirmationRequired));
}

/// A code that nobody used is voided before its end, whenever the watch began to look.
#[test]
fn idp_8_5_an_unused_code_never_ends_by_itself() {
    for offset in [0, 1, 17, 29, 30, 31, 45, 59] {
        let (world, mut running) = World::with(&["ana"], &[]);
        let invitation = running.invite("Elena", Assignment::Reader);
        let registering = running.people.use_link(invitation.link.expose(), SOURCE).expect("used");
        let code = World::code(&registering);
        world.clock.advance(Duration::from_secs(offset));
        let begins = world.clock.now();
        while world.clock.now().duration_since(begins).expect("later") < 6 * MINUTE {
            running.look();
            world.clock.advance(running.watch.next_look());
        }
        // Put back into its time, before the watch sees it: one that ended by itself would work again.
        world.clock.move_system_clock(begins);
        assert!(!world.provider.use_code(&code), "{offset}");
    }
}

/// Case 2, by two at once: the check and the change are one step.
#[test]
fn acs_3_2_case_2_two_administrators_lower_each_other_at_the_same_instant() {
    for _ in 0..20 {
        let (_world, running) = World::with(&["ana", "leo"], &[]);
        let orders = [("ana", "leo"), ("leo", "ana")].map(|(by, on)| {
            let asker = running.confirmed(by, ConfirmedAction::LowerAdministrator, on);
            (running.people.clone(), asker, subject(on))
        });
        let together = Arc::new(std::sync::Barrier::new(2));
        let lowered = orders.map(|(people, asker, on)| {
            let together = together.clone();
            std::thread::spawn(move || {
                together.wait();
                people.change_role(&asker, &on, Assignment::Reader).is_ok()
            })
        });
        let lowered = lowered.map(|thread| thread.join().expect("no panic"));
        assert_eq!(lowered.iter().filter(|done| **done).count(), 1);
        assert_eq!(running.people.people().active_administrators(), 1);
    }
}
