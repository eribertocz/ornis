//! What an administrator did reaches the others (ACS-3.7), whatever is cut or fails, and the errors of the people.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/people.rs"]
mod support;

use ornis::identity::{
    Asker, Outbox, PeopleError, client_failed, letters, not_in_group, not_recognized, role_unknown, tell as news,
    text_of,
};
use ornis::not_wanted::Wish;
use ornis_access::{Assignment, ConfirmedAction, Mapping, Refused};
use ornis_catalog::{Catalog, Catalogs, Language};
use ornis_clock::{Clock, Zone};
use ornis_identity::{ClientFailed, NotRecognized};
use ornis_notices::{Board, Letter, MemoryMail, Person, Role, Viewer};
use ornis_one_time_link::LinkError;
use ornis_random::{SystemRandomness, TaskIdentifier};
use ornis_record::{Action, Actor, NewEntry, Outcome, Target, TargetMember};
use std::collections::BTreeSet;
use std::sync::Arc;
use support::{ISSUER, Running, World, subject};

fn person(name: &str) -> Person {
    Person {
        issuer: ISSUER.to_owned(),
        subject: name.to_owned(),
    }
}

/// How often each acting administrator is told to `name`, with the text of the last action.
fn told(board: &Board, name: &str) -> Vec<(u32, String)> {
    let viewer = Viewer {
        person: person(name),
        roles: BTreeSet::from([Role::Administrator]),
    };
    let zone = Zone::named("America/Bogota").expect("a zone");
    let of_changes = |notice: &&&ornis_notices::Notice| notice.cause.ends_when_closed();
    let seen = board.seen_by(&viewer);
    let changes = seen.iter().filter(of_changes);
    changes
        .map(|notice| (notice.count, english().render(&notice.cause.message(&zone))))
        .collect()
}

fn english() -> Catalog {
    let catalogs = Catalogs::read().expect("the catalogs");
    catalogs.of(Language::ENGLISH).expect("English").clone()
}

/// Look at the record as `ornis run` does, and send the mails to `mail`.
fn tell(world: &World, running: &mut Running, mail: &MemoryMail) {
    let people = running.people.people();
    let done = news(&mut running.board, &running.engine.record, &people, world.clock.now());
    let zone = Zone::named("America/Bogota").expect("a zone");
    let mut outbox = Outbox::new(Arc::new(mail.clone()));
    outbox.add(done.iter().flat_map(|done| letters(done, &people, &english(), &zone)));
    outbox.send();
}

/// The persons who received a mail since the last time, in their order.
fn receivers(mail: &MemoryMail, from: usize) -> Vec<String> {
    let sent = mail.sent();
    sent[from..].iter().map(|(person, _)| person.subject.clone()).collect()
}

fn change(running: &Running, by: &str, who: &str, role: Assignment, action: ConfirmedAction) {
    let asker = running.confirmed(by, action, who);
    let changed = running.people.change_role(&asker, &subject(who), role);
    changed.expect("changed");
}

/// Cases 6 and 17: a notice for the others, and a mail for all of them and the person.
#[test]
fn acs_3_7_case_6_case_17_the_others_have_a_notice_and_everybody_a_mail() {
    let (world, mut running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    let mail = MemoryMail::default();
    tell(&world, &mut running, &mail);
    assert!(mail.sent().is_empty(), "what was before is no news");
    change(
        &running,
        "ana",
        "mia",
        Assignment::Administrator,
        ConfirmedAction::NameAdministrator,
    );
    tell(&world, &mut running, &mail);
    let text = "ana made an important change: Role changed. Check that it was expected.".to_owned();
    for (viewer, expected) in [
        ("ana", vec![]),
        ("leo", vec![(1, text.clone())]),
        ("mia", vec![(1, text)]),
    ] {
        assert_eq!(told(&running.board, viewer), expected, "{viewer}");
    }
    assert_eq!(receivers(&mail, 0), ["ana", "leo", "mia"]);
    let (_, letter) = &mail.sent()[0];
    assert_eq!(letter.subject, "Ornis: a change that you should know");
    assert_eq!(
        letter.text,
        "Role changed: mia. Who: ana. When: 2027-01-15 03:10 (America/Bogota). If you did not expect it, ask ana in \
         person or by phone."
    );
    // Lowered, it is told by mail and has no notice any more.
    change(
        &running,
        "ana",
        "mia",
        Assignment::Reader,
        ConfirmedAction::LowerAdministrator,
    );
    tell(&world, &mut running, &mail);
    assert_eq!(receivers(&mail, 3), ["ana", "leo", "mia"]);
    // What is no action of ACS-3.5 tells nobody, and nothing is told twice.
    let signed_in = Running::signed_in("ana");
    running
        .people
        .change_role(&signed_in, &subject("mia"), Assignment::Author)
        .expect("changed");
    running
        .people
        .deactivate(&signed_in, &subject("mia"))
        .expect("deactivated");
    running.invite("Elena", Assignment::Reader);
    for _ in 0..2 {
        tell(&world, &mut running, &mail);
    }
    assert_eq!((mail.sent().len(), told(&running.board, "leo")[0].0), (6, 2));
    // Each action that is confirmed.
    let link = running.confirmed("leo", ConfirmedAction::GiveRegistrationLink, "ana");
    running
        .people
        .registration_link(&link, &subject("ana"))
        .expect("a link");
    tell(&world, &mut running, &mail);
    assert_eq!(told(&running.board, "ana")[0].0, 1);
    let remove = running.confirmed("leo", ConfirmedAction::RemoveAdministrator, "ana");
    running.people.remove(&remove, &subject("ana")).expect("removed");
    tell(&world, &mut running, &mail);
    assert_eq!(receivers(&mail, 8), ["ana", "leo"], "who was removed is told too");
    let texts = format!(
        "{:?}",
        mail.sent()
            .iter()
            .map(|(_, letter)| letter.text.clone())
            .collect::<Vec<_>>()
    );
    assert!(!texts.contains("http") && !texts.contains(ISSUER));
}

/// Case 17a: what an administrator changes of the backups, of the seals, and an uninstall.
#[test]
fn acs_3_7_case_17a_the_backups_the_seals_and_an_uninstall_tell_the_others() {
    let (world, mut running) = World::with(&["ana", "leo"], &[]);
    let mail = MemoryMail::default();
    tell(&world, &mut running, &mail);
    let write =
        |running: &Running, action: Action, item: Option<&str>, outcome: Option<Outcome>, task: TaskIdentifier| {
            let target = item.map_or(Target::new(), |item| Target::new().with(TargetMember::Item, item));
            let entry = NewEntry {
                actor: Actor::Person {
                    issuer: ISSUER.to_owned(),
                    subject: "ana".to_owned(),
                },
                action,
                target: outcome.map_or(target.clone(), |outcome| target.with_outcome(outcome)),
                task,
            };
            let mut record = running.engine.record.lock().expect("no panic");
            record.append(&world.clock, entry).expect("written");
        };
    let task = || TaskIdentifier::draw(&SystemRandomness).expect("random");
    // One order that changes three settings, two of which have the same words.
    let of_backups = task();
    for item in ["backup.folder", "backup.daily_kept", "backup.weekly_kept"] {
        write(&running, Action::SettingChanged, Some(item), None, of_backups);
    }
    write(
        &running,
        Action::SettingChanged,
        Some("seals.outside_copy"),
        None,
        task(),
    );
    write(&running, Action::ChoiceNotWanted, Some("outside-copy"), None, task());
    write(&running, Action::UninstallRequested, None, None, task());
    // These tell nobody.
    write(
        &running,
        Action::SettingChanged,
        Some("installation.language"),
        None,
        task(),
    );
    write(
        &running,
        Action::ChoiceNotWanted,
        Some("second-administrator"),
        None,
        task(),
    );
    write(
        &running,
        Action::ChoiceNotWanted,
        Some("outside-copy"),
        Some(Outcome::Undone),
        task(),
    );
    tell(&world, &mut running, &mail);
    let sent = mail.sent();
    let first = |(_, letter): &(Person, Letter)| letter.text.split(". ").next().unwrap_or_default().to_owned();
    let texts: Vec<String> = sent.iter().map(first).collect();
    let expected = [
        "Setting changed: folder of the backups",
        "Setting changed: number of backups that are kept",
        "Setting changed: outside copy of the seals",
        "Marked as not wanted: outside copy of the seals",
        "Uninstalling Ornis was asked for",
    ];
    assert_eq!(texts, expected.map(|text| [text, text]).concat());
    assert_eq!(receivers(&mail, 0), ["ana", "leo"].repeat(5));
    assert!(told(&running.board, "ana").is_empty());
    let last = "ana made an important change: Uninstalling Ornis was asked for. Check that it was expected.";
    assert_eq!(told(&running.board, "leo"), [(5, last.to_owned())]);
    // The notice says which one too, in the words of a person.
    write(
        &running,
        Action::SettingChanged,
        Some("backup.weekly_kept"),
        None,
        task(),
    );
    tell(&world, &mut running, &mail);
    let last =
        "ana made an important change: Setting changed: number of backups that are kept. Check that it was expected.";
    assert_eq!(told(&running.board, "leo"), [(6, last.to_owned())]);
}

/// Case 6b: one row with its count, closed and opened again; and nobody to tell.
#[test]
fn acs_3_7_case_6b_one_notice_for_each_acting_administrator() {
    let (world, mut running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    let mail = MemoryMail::default();
    tell(&world, &mut running, &mail);
    for (role, action) in [
        (Assignment::Administrator, ConfirmedAction::NameAdministrator),
        (Assignment::Reader, ConfirmedAction::LowerAdministrator),
    ] {
        change(&running, "ana", "mia", role, action);
    }
    tell(&world, &mut running, &mail);
    assert_eq!(told(&running.board, "leo")[0].0, 2);
    let leo = Viewer {
        person: person("leo"),
        roles: BTreeSet::from([Role::Administrator]),
    };
    let seen = running.board.seen_by(&leo);
    let cause = seen.iter().find(|notice| notice.cause.ends_when_closed());
    let cause = cause.expect("told").cause.clone();
    running.board.close(&cause, &leo).expect("closed");
    change(
        &running,
        "ana",
        "mia",
        Assignment::Administrator,
        ConfirmedAction::NameAdministrator,
    );
    tell(&world, &mut running, &mail);
    assert_eq!(told(&running.board, "leo")[0].0, 1);

    let (world, mut alone) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
    tell(&world, &mut alone, &mail);
    let link = alone.confirmed("ana", ConfirmedAction::GiveRegistrationLink, "leo");
    alone.people.registration_link(&link, &subject("leo")).expect("a link");
    tell(&world, &mut alone, &mail);
    assert_eq!(told(&alone.board, "leo"), []);
    let nobody = Viewer {
        person: person("nobody"),
        roles: BTreeSet::from([Role::Administrator]),
    };
    assert!(
        !alone
            .board
            .seen_by(&nobody)
            .iter()
            .any(|notice| notice.cause.ends_when_closed())
    );
}

/// Whoever has a stolen session and the power switch: the notice is in the record until the board has it.
#[test]
fn acs_3_7_a_cut_neither_loses_nor_repeats_the_notice() {
    let (world, mut running) = World::with(&["ana", "leo"], &[("mia", Assignment::Reader)]);
    let mail = MemoryMail::default();
    tell(&world, &mut running, &mail);
    let kept = running.board.clone();
    change(
        &running,
        "ana",
        "mia",
        Assignment::Administrator,
        ConfirmedAction::NameAdministrator,
    );
    // Cut before the notices were written: they are as they were, and the record has the action.
    let mut running = world.start();
    running.board = kept;
    tell(&world, &mut running, &mail);
    assert_eq!(told(&running.board, "leo")[0].0, 1);
    // Cut after it.
    let kept = running.board.clone();
    let mut running = world.start();
    running.board = kept;
    tell(&world, &mut running, &mail);
    assert_eq!(told(&running.board, "leo")[0].0, 1);
    // The record of a restore is shorter than what was told.
    running.board.tell_up_to(1_000);
    tell(&world, &mut running, &mail);
    change(
        &running,
        "ana",
        "mia",
        Assignment::Reader,
        ConfirmedAction::LowerAdministrator,
    );
    tell(&world, &mut running, &mail);
    assert_eq!(told(&running.board, "leo")[0].0, 2);
}

#[test]
fn acs_3_7_a_mail_that_fails_is_tried_again_and_stops_nothing() {
    let mail = MemoryMail::default();
    let mut outbox = Outbox::new(Arc::new(mail.clone()));
    let letter = Letter {
        subject: "a".to_owned(),
        text: "b".to_owned(),
    };
    outbox.add([(person("ana"), letter.clone())]);
    mail.fail(true);
    outbox.send();
    assert_eq!((outbox.waiting(), mail.sent().len()), (1, 0));
    mail.fail(false);
    outbox.send();
    assert_eq!((outbox.waiting(), mail.sent().len()), (0, 1));
    mail.fail(true);
    outbox.add((0..2_000).map(|_| (person("ana"), letter.clone())));
    assert_eq!(outbox.waiting(), 1_000);
    for _ in 0..10 {
        outbox.send();
    }
    assert_eq!(outbox.waiting(), 0, "not for ever");
}

/// The answers of an administrator to what the console asks.
#[test]
fn acs_3_3_acs_3_8_an_answer_is_recorded_and_solves_the_notice() {
    let (world, mut running) = World::with(&["ana"], &[("leo", Assignment::Reader)]);
    let has = |running: &Running, key: &str| {
        let viewer = Viewer {
            person: person("ana"),
            roles: BTreeSet::from([Role::Administrator]),
        };
        let seen = running.board.seen_by(&viewer);
        seen.iter().any(|notice| notice.cause.key().identifier() == key)
    };
    running.look();
    assert!(has(&running, "notice.second-administrator"));
    let ana = Running::signed_in("ana");
    let leo = Asker::SignedIn(subject("leo"));
    assert_eq!(
        running.people.wish_for_administrators(&leo, Wish::NotWanted),
        Err(PeopleError::NotAllowed)
    );
    assert_eq!(running.people.review_administrators(&leo), Err(PeopleError::NotAllowed));
    running
        .people
        .wish_for_administrators(&ana, Wish::NotWanted)
        .expect("recorded");
    world.clock.advance(std::time::Duration::from_secs(183 * 24 * 60 * 60));
    running.look();
    assert!(!has(&running, "notice.second-administrator") && has(&running, "notice.review-administrators"));
    running.people.review_administrators(&ana).expect("recorded");
    running.look();
    assert!(!has(&running, "notice.review-administrators"));
    let written = world.written();
    assert!(written.contains(r#""action":"administrators.reviewed""#));
    assert!(written.contains(r#""action":"choice.not_wanted""#));
}

/// Every error of this part that a person reads.
#[test]
fn exp_4_1_every_error_of_the_people_says_what_to_do() {
    let (_world, running) = World::with(&["ana"], &[]);
    let people = running.people.people();
    let line = |error: PeopleError| {
        error
            .message(&people)
            .map(|error| english().render_error(&error).line())
    };
    let last = line(PeopleError::Refused(Refused::LastAdministrator)).expect("a text");
    assert!(
        last.starts_with("Only ana manages Ornis and can sign in. Nothing changed."),
        "{last}"
    );
    let texts = [
        Assignment::of_key("owner")
            .err()
            .map(|refused| english().render_error(&role_unknown(refused)).line()),
        line(PeopleError::Confirmation(ornis_access::ConfirmationRequired)),
        line(PeopleError::Link(LinkError::Used)),
        line(PeopleError::Link(LinkError::Expired)),
        line(PeopleError::Link(LinkError::Misplaced)),
        Some(english().render_error(&not_recognized(&NotRecognized::NotOidc)).line()),
        Some(
            english()
                .render_error(&not_recognized(&NotRecognized::AddressRefused))
                .line(),
        ),
        Some(
            english()
                .render_error(&not_recognized(&NotRecognized::IssuerMismatch("https://b".into())))
                .line(),
        ),
        Some(
            english()
                .render_error(&client_failed(ClientFailed::Unknown, "Ceyx"))
                .line(),
        ),
        Mapping::new("admins".to_owned())
            .admits_administrator(None)
            .err()
            .map(|refused| english().render_error(&not_in_group(refused)).line()),
    ];
    for (number, text) in texts.into_iter().enumerate() {
        let text = text.expect("a text");
        assert!(
            text.ends_with(']') && text.contains("[ORN_") && !text.contains('{'),
            "{number} {text}"
        );
    }
    assert_eq!(line(PeopleError::NotAllowed), None);
    // No screen offers it: it is a defect of who calls, and not an unknown role.
    assert_eq!(line(PeopleError::Refused(Refused::Role)), None);
    let shown: BTreeSet<&str> = [Action::RoleChanged, Action::PersonRemoved, Action::SettingChanged]
        .into_iter()
        .filter_map(|action| text_of(action).map(|key| key.identifier()))
        .collect();
    assert_eq!(shown.len(), 3);
}
