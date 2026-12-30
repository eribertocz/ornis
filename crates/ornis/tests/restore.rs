//! Restoring a backup over the installation that made it (BKP-5), and undoing that.
#![allow(
    clippy::expect_used,
    reason = "a test file: a failed expectation is a failed test; ENG-1.2 forbids `expect` outside tests"
)]

#[path = "support/restores.rs"]
mod support;

use ornis::backup::Kind;
use ornis::identity::Asker;
use ornis::pause::{PAUSE_FILE, Pauses};
use ornis::restore::{Allowed, NotRestored, Typed, WaitsFor};
use ornis::rotation::Order;
use ornis_access::{Assignment, ConfirmedAction, Standing};
use ornis_backup::RecoveryKey;
use ornis_catalog::ErrorKey;
use ornis_clock::Clock;
use ornis_identity::IdentityProvider;
use ornis_one_time_link::{Links, Purpose};
use ornis_random::SystemRandomness;
use ornis_record::{Action, Actor, Outcome, TargetMember};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use support::rotating::backups::{DAY, read};
use support::{Running, World, next_day, restored, rotations, subject};

/// The members of the entries `restore`: `since`, `item` and `outcome`.
fn said(running: &Running) -> Vec<(String, String, Option<Outcome>)> {
    let entries = running.entries().into_iter();
    let entries = entries.filter(|entry| entry.action.known() == Some(Action::Restore));
    entries
        .map(|entry| {
            let target = &entry.target.known;
            let member = |member| target.get(member).expect("a member").to_owned();
            (
                member(TargetMember::Since),
                member(TargetMember::Item),
                target.outcome(),
            )
        })
        .collect()
}

#[test]
fn bkp_5_7_and_bkp_5_2_case_8_the_installation_answers_as_at_the_instant_of_the_backup() {
    let world = World::new("whole");
    world.add("leo", Assignment::Author);
    let monday = world.start().back_up();
    let people = world.start().everybody();
    next_day(&world, "of the second day");
    let running = world.start();
    let before = running.entries();
    let ended = restored(&world, &running, &monday, world.sheet());
    assert_eq!(ended.since, monday.instant);
    assert_eq!((ended.from_backup, ended.not_given), (Vec::new(), Vec::new()));
    assert_eq!(world.written(), "of the first day");
    assert_eq!(
        running.everybody().person(&subject("leo")),
        people.person(&subject("leo"))
    );
    running.is_open(&world, "restored");
    // The record goes on: what was asked, and how it ended, each with the instant and what was restored (BKP-5.7).
    let entries = running.entries();
    assert_eq!(entries[..before.len()], before);
    let since = monday.instant.written();
    let entry = |outcome| (since.clone(), "backup".to_owned(), outcome);
    assert_eq!(said(&running), [entry(None), entry(Some(Outcome::Done))]);
    assert!(
        *support::restoring::locked(&world.copied) > 0,
        "the outside copy has what was asked"
    );
    // What was before is an archive, which no backup counts nor deletes.
    let kept = running.backups.doors.kept.now();
    let archives: Vec<_> = kept.backups.iter().filter(|kept| kept.kind == Kind::Archive).collect();
    assert_eq!((archives.len(), kept.here().count()), (1, 1));
    let name = archives[0].file().expect("a name");
    assert!(name.as_str().starts_with("ornis-archive-"), "{name:?}");
    assert!(world.rotating.computer.files().contains(&name.as_str().to_owned()));
}

#[test]
fn prc_3_2_case_22_2_a_restore_neither_ends_a_pause_nor_brings_one() {
    let world = World::new("paused");
    let running = world.start();
    let monday = running.back_up();
    let pauses = Pauses {
        doors: running.backups.doors.clone(),
    };
    let state = &world.rotating.computer.state;
    let pause = |file: Option<Vec<u8>>| file.map(|file| String::from_utf8(file).expect("text"));
    assert!(pauses.pause(&running.engine, &pauses, Actor::ORNIS).expect("paused"));
    let written = pause(read(state, PAUSE_FILE));
    let stopped = world.rotating.computer.stopped();
    assert!(written.is_some() && !stopped.is_empty());
    // That of now goes on, over a backup of before it.
    restored(&world, &running, &monday, world.sheet());
    assert_eq!(pause(read(state, PAUSE_FILE)), written);
    assert_eq!(world.rotating.computer.stopped(), stopped);
    // One of the backup does not come back.
    let paused = running.back_up();
    assert!(pauses.resume(&running.engine, &pauses, Actor::ORNIS).expect("resumed"));
    next_day(&world, "of the second day");
    restored(&world, &running, &paused, world.sheet());
    assert_eq!(pause(read(state, PAUSE_FILE)), None);
    running.is_open(&world, "restored");
}

#[test]
fn bkp_5_2_case_7_without_a_fresh_sign_in_nothing_is_restored() {
    let world = World::new("unconfirmed");
    let running = world.start();
    let monday = running.back_up();
    next_day(&world, "of the second day");
    let found = running.restores.look(&Running::source(&monday), Some(&world.sheet()));
    let found = found.expect("found");
    let entries = running.entries();
    let of_another = Allowed::Confirmed(rotations::authorized(ConfirmedAction::RotateKeys));
    let refused = running.restore_as(of_another, &found, Some(world.sheet()));
    assert_eq!(
        refused.expect_err("refused").code(),
        Some("ORN_ACS_CONFIRMATION_REQUIRED")
    );
    // The link of an invited person allows nothing, and that of the rescue nothing without the sheet.
    for (purpose, typed) in [(Purpose::Invitation, Some(world.sheet())), (Purpose::Rescue, None)] {
        let refused = running.restore_as(link(&world, purpose), &found, typed);
        assert_eq!(
            refused.expect_err("refused").code(),
            Some("ORN_ACS_CONFIRMATION_REQUIRED"),
            "{purpose:?}"
        );
    }
    assert_eq!(
        (running.entries(), world.written()),
        (entries, "of the second day".into())
    );
    assert_eq!(world.folders.kept_key(), None);
}

/// Somebody with a link for `purpose`, that it used.
fn link(world: &World, purpose: Purpose) -> Allowed {
    let clock = Arc::new(world.rotating.computer.clock.clone());
    let disk = Arc::new(world.rotating.computer.state.clone());
    let mut links = Links::open(disk, clock.clone(), clock, Arc::new(SystemRandomness)).expect("the links");
    let made = links.make(purpose, None).expect("made");
    let used = links.redeem(made.expose(), std::net::IpAddr::from([127, 0, 0, 1]));
    Allowed::Link(used.expect("used").link)
}

#[test]
fn bkp_5_2_case_13_the_link_of_the_rescue_and_the_sheet_restore_and_only_that_link_goes_on() {
    let world = World::new("rescue");
    let monday = world.start().back_up();
    // An invitation that was open on Monday, and the provider that does not start any more.
    next_day(&world, "of the second day");
    let running = world.start();
    let people = running.people();
    let invited = people.invite(&Asker::SignedIn(subject("eva")), "Zoe", None, Assignment::Reader);
    let tuesday = running.back_up();
    drop((invited.expect("invited"), monday));
    next_day(&world, "of the third day");
    world.rotating.host.becomes(ornis::identity::ProviderPhase::Stopped);
    let allowed = link(&world, Purpose::Rescue);
    let Allowed::Link(driver) = &allowed else {
        unreachable!()
    };
    let driver = driver.digest.clone();
    let running = world.start();
    let found = running.restores.look(&Running::source(&tuesday), Some(&world.sheet()));
    let ended = running.restore_as(allowed, &found.expect("found"), Some(world.sheet()));
    assert!(ended.is_ok(), "{ended:?}\n{}", world.story());
    assert_eq!(world.written(), "of the second day");
    running.is_open(&world, "rescued");
    let rescued = running.entries();
    let rescued = rescued
        .iter()
        .filter(|entry| entry.action.known() == Some(Action::Restore));
    assert!(rescued.clone().count() == 2 && rescued.clone().all(|entry| entry.actor == Actor::RESCUE));
    let links = Links::open(
        Arc::new(world.rotating.computer.state.clone()),
        Arc::new(world.rotating.computer.clock.clone()),
        Arc::new(world.rotating.computer.clock.clone()),
        Arc::new(SystemRandomness),
    );
    let links = links.expect("the links");
    let alive: Vec<_> = links.all().iter().filter(|link| link.is_alive()).collect();
    assert_eq!(alive.len(), 1);
    assert_eq!(alive[0].digest, driver);
}

#[test]
fn bkp_5_1_a_wrong_key_a_wrong_code_and_another_row_change_nothing() {
    let world = World::new("wrong");
    let running = world.start();
    let monday = running.back_up();
    next_day(&world, "of the second day");
    let (entries, files) = (running.entries(), world.rotating.computer.files());
    let right = world.sheet();
    let wrong_key = Typed {
        recovery: RecoveryKey::generate().expose(),
        ..right.clone()
    };
    let wrong_code = Typed {
        check_code: "0".repeat(64),
        ..right.clone()
    };
    for (typed, code, text) in [
        (wrong_key, "ORN_BKP_KEY_WRONG", ErrorKey::RESTORE_KEY),
        (wrong_code, "ORN_BKP_SIGNATURE_INVALID", ErrorKey::RESTORE_CHECK_CODE),
    ] {
        let refused = running.restore(&monday, typed).expect_err("refused");
        assert_eq!(refused.code(), Some(code));
        let NotRestored::File(not_read) = refused else {
            unreachable!()
        };
        assert_eq!(not_read.message().expect("a text").key(), text);
    }
    // As a person types them: with spaces, line breaks and the other case.
    let typed = Typed {
        recovery: right.recovery.to_lowercase().replace('1', "1 \n").into(),
        check_code: right.check_code.to_uppercase().replace('0', "0 "),
    };
    assert_eq!((running.entries(), world.rotating.computer.files()), (entries, files));
    assert_eq!(world.written(), "of the second day");
    restored(&world, &running, &monday, typed);
    assert_eq!(world.written(), "of the first day");
}

#[test]
fn bkp_5_6_case_11_who_was_removed_after_the_backup_stays_so_and_nothing_of_before_is_open() {
    let world = World::new("removed");
    world.add("leo", Assignment::Author);
    let provider = &world.rotating.provider;
    let code = provider
        .login_code(&subject("eva"), Duration::from_secs(3600))
        .expect("a code");
    provider.use_code(&provider.login_code(&subject("eva"), DAY).expect("a code"));
    let running = world.start();
    running
        .people()
        .shared()
        .codes
        .lock()
        .expect("no panic")
        .add(&subject("eva"), &code, world.rotating.computer.clock.now() + DAY * 30)
        .expect("kept");
    let invited = running
        .people()
        .invite(&Asker::SignedIn(subject("eva")), "Zoe", None, Assignment::Reader)
        .expect("invited");
    let monday = running.back_up();
    let removed = running
        .people()
        .remove(&Asker::SignedIn(subject("eva")), &subject("leo"));
    removed.expect("removed");
    next_day(&world, "of the second day");
    let running = world.start();
    restored(&world, &running, &monday, world.sheet());
    let people = running.everybody();
    assert!(people.person(&subject("leo")).expect("known").is_removed);
    assert_eq!(provider.account(&subject("leo")).expect("answered"), None);
    assert_eq!(provider.open(&subject("eva")), (0, 0));
    assert!(!provider.use_code(&code), "a code of Monday");
    let used = running.people().use_link(invited.link.expose(), [127, 0, 0, 1].into());
    assert!(used.is_err(), "a link of Monday");
    assert_eq!(
        people.person(&invited.subject).expect("known").standing,
        Standing::Invited
    );
}

#[test]
fn bkp_5_12_case_31_what_holds_at_the_end_counts_whatever_the_clock_says() {
    let world = World::new("at-the-end");
    for (name, role) in [
        ("leo", Assignment::Reader),
        ("ada", Assignment::Author),
        ("max", Assignment::Administrator),
        ("kim", Assignment::Reader),
    ] {
        world.add(name, role);
    }
    let running = world.start();
    let eva = || Asker::SignedIn(subject("eva"));
    let deactivated = running.people().deactivate(&eva(), &subject("kim"));
    deactivated.expect("deactivated");
    let monday = running.back_up();
    // The clock goes back a day after the backup.
    let now = world.rotating.computer.clock.now();
    world.rotating.computer.clock.move_system_clock(now - DAY);
    let people = running.people();
    people.activate(&eva(), &subject("kim")).expect("activated");
    people.remove(&eva(), &subject("leo")).expect("removed");
    people.deactivate(&eva(), &subject("ada")).expect("deactivated");
    people.activate(&eva(), &subject("ada")).expect("activated");
    let lowering = running.confirmed("eva", ConfirmedAction::LowerAdministrator, "max");
    people
        .change_role(&lowering, &subject("max"), Assignment::Reader)
        .expect("lowered");
    people
        .change_role(&eva(), &subject("max"), Assignment::Author)
        .expect("raised");
    let zoe = people
        .invite(&eva(), "Zoe", None, Assignment::Reader)
        .expect("invited")
        .subject;
    let running = world.start();
    let ended = restored(&world, &running, &monday, world.sheet());
    let people = running.everybody();
    let person = |name| people.person(&subject(name)).expect("known");
    assert!(person("leo").is_removed);
    assert_eq!(person("ada").group(), Some(Assignment::Author));
    assert_eq!(person("max").group(), Some(Assignment::Author));
    assert_eq!(people.person(&zoe), None);
    // Its activation came after the backup too.
    assert!(person("kim").is_deactivated);
    let not_given: BTreeSet<_> = ended.not_given.into_iter().collect();
    assert_eq!(not_given, BTreeSet::from([subject("kim"), zoe]));
}

#[test]
fn bkp_5_6_case_18_the_services_are_held_until_an_administrator_is_named_and_then_the_other_is_removed() {
    let world = World::new("only-one");
    world.add("leo", Assignment::Reader);
    let monday = world.start().back_up();
    let running = world.start();
    let people = running.people();
    let naming = running.confirmed("eva", ConfirmedAction::NameAdministrator, "leo");
    people
        .change_role(&naming, &subject("leo"), Assignment::Administrator)
        .expect("named");
    let removing = running.confirmed("leo", ConfirmedAction::RemoveAdministrator, "eva");
    people.remove(&removing, &subject("eva")).expect("removed");
    next_day(&world, "of the second day");
    let running = world.start();
    let waits = running.restore(&monday, world.sheet()).expect_err("it waits");
    assert!(matches!(waits, NotRestored::Waits(_)), "{waits:?}\n{}", world.story());
    let NotRestored::Waits(waits) = waits else { return };
    assert!(matches!(&*waits, WaitsFor::Administrator(people) if people.person(&subject("leo")).is_some()));
    let is_held = || {
        assert!(!world.rotating.computer.stopped().is_empty() && world.state("hold.json").is_some());
        assert_eq!(world.rotating.host.setting("HOST").as_deref(), Some("127.0.0.1"));
        assert!(!running.everybody().person(&subject("eva")).expect("known").is_removed);
    };
    is_held();
    // Nobody who was removed is named, and time alone changes nothing.
    assert!(matches!(running.name("eva"), Some(Err(NotRestored::Waits(_)))));
    assert!(matches!(running.go_on(), Some(Err(NotRestored::Waits(_)))));
    is_held();
    running.name("leo").expect("asked").expect("restored");
    let people = running.everybody();
    assert!(people.person(&subject("eva")).expect("known").is_removed);
    assert_eq!(
        people.person(&subject("leo")).expect("known").role,
        Assignment::Administrator
    );
    running.is_open(&world, "named");
    assert_eq!(running.restores.waits_for(), None);
}

#[test]
fn bkp_5_6_case_18_or_until_one_is_created_and_has_its_passkey() {
    let world = World::new("created");
    world.add("leo", Assignment::Reader);
    let monday = world.start().back_up();
    let running = world.start();
    let people = running.people();
    let naming = running.confirmed("eva", ConfirmedAction::NameAdministrator, "leo");
    people
        .change_role(&naming, &subject("leo"), Assignment::Administrator)
        .expect("named");
    let removing = running.confirmed("leo", ConfirmedAction::RemoveAdministrator, "eva");
    people.remove(&removing, &subject("eva")).expect("removed");
    let running = world.start();
    assert!(matches!(
        running.restore(&monday, world.sheet()),
        Err(NotRestored::Waits(_))
    ));
    let page = running
        .restores
        .create_administrator("Noa")
        .expect("asked")
        .expect("a page");
    assert!(
        matches!(running.go_on(), Some(Err(NotRestored::Waits(_)))),
        "no passkey yet"
    );
    let provider = &world.rotating.provider;
    let code = page.expose().rsplit('/').next().expect("a code").to_owned();
    assert!(provider.use_code(&ornis_identity::Secret::new(code)));
    let everybody = running.everybody();
    let noa = everybody
        .present()
        .find(|person| person.name == "Noa")
        .expect("created");
    provider.add_passkey(&noa.subject).expect("a passkey");
    running.go_on().expect("asked").expect("restored");
    let people = running.everybody();
    assert!(
        people
            .person(&noa.subject)
            .expect("known")
            .is_active_administrator(support::ISSUER)
    );
    assert!(people.person(&subject("eva")).expect("known").is_removed);
    running.is_open(&world, "created");
}

#[test]
fn bkp_5_5_case_16_a_restore_is_undone_from_its_archive_without_any_key() {
    let world = World::new("undone");
    let monday = world.start().back_up();
    next_day(&world, "of the second day");
    let running = world.start();
    assert_eq!(running.restores.archive(), None);
    restored(&world, &running, &monday, world.sheet());
    next_day(&world, "of the third day");
    let running = world.start();
    let archive = running.restores.archive().expect("an archive");
    let found = running.restores.look(&archive, None).expect("found");
    running.restore_found(&found, None).expect("undone");
    assert_eq!(world.written(), "of the second day");
    running.is_open(&world, "undone");
    let last = said(&running).pop().expect("an entry");
    assert_eq!(last, (found.instant.written(), "archive".into(), Some(Outcome::Done)));
    // The undo has its own archive, so it is undone too.
    let again = running.restores.archive().expect("an archive");
    assert_ne!(again, archive);
    let found = running.restores.look(&again, None).expect("found");
    // At the very same second its archive would take the place of the file that is restored.
    let refused = running.restore_found(&found, None);
    assert!(matches!(refused, Err(NotRestored::Task(_))), "{refused:?}");
    assert_eq!(world.written(), "of the second day");
    running.is_open(&world, "as before");
    world.rotating.computer.clock.advance(Duration::from_secs(1));
    running.restore_found(&found, None).expect("undone");
    assert_eq!(world.written(), "of the third day");
}

#[test]
fn bkp_5_2_an_archive_is_deleted_only_when_that_is_confirmed_and_the_record_says_it() {
    let world = World::new("deleted");
    let monday = world.start().back_up();
    next_day(&world, "of the second day");
    let running = world.start();
    restored(&world, &running, &monday, world.sheet());
    let archive = running.restores.archive().expect("an archive");
    let of_another = rotations::authorized(ConfirmedAction::Restore);
    assert!(running.restores.delete_archive(of_another, &archive).is_err());
    assert_eq!(running.restores.archive().as_ref(), Some(&archive));
    let authorized = rotations::authorized(ConfirmedAction::DeleteArchive);
    running.restores.delete_archive(authorized, &archive).expect("deleted");
    assert_eq!(running.restores.archive(), None);
    let last = running.entries().pop().expect("an entry");
    assert_eq!(last.action.known(), Some(Action::ArchiveRemoved));
    let files = world.rotating.computer.files();
    assert!(!files.iter().any(|name| name.contains("archive")), "{files:?}");
    assert!(read(&world.rotating.computer.state, "backups.json").is_some());
}

#[test]
fn bkp_5_11_case_27_and_case_19_what_was_rotated_after_the_backup_is_rotated_again() {
    let world = World::new("rotated");
    let running = world.start();
    let monday = running.back_up();
    let of_monday = world.sheet();
    let held = world.rotating.held();
    let rotated = running
        .rotations
        .rotate(
            (&running.engine, &running.rotations),
            rotations::authorized(ConfirmedAction::RotateKeys),
            Order {
                recovery: Some(world.rotating.typed()),
                with_root: true,
                permission: None,
            },
        )
        .expect("rotated");
    let code = rotated.check_code.expect("a check code");
    running.rotations.keep_check_code(&code).expect("kept");
    next_day(&world, "of the second day");
    let tuesday = running.back_up();
    assert_eq!(tuesday.check_code.as_deref(), Some(code.as_str()));
    let of_tuesday = world.rotating.held();
    let signed = world.rotating.host.signing_key();
    let running = world.start();
    restored(&world, &running, &monday, of_monday);
    let now = world.rotating.held();
    assert_eq!(world.written(), "of the first day");
    assert_eq!(now.authority, of_tuesday.authority, "the root of Tuesday");
    assert_eq!(world.sheet().check_code, code, "the sheet of Tuesday");
    for owner in ["nucifraga", "ornis"] {
        assert_ne!(now.secrets[owner], held.secrets[owner], "{owner}: that of Monday");
        assert_ne!(
            now.secrets[owner], of_tuesday.secrets[owner],
            "{owner}: that of Tuesday"
        );
    }
    assert_eq!(
        (signed, world.rotating.host.signing_key()),
        (1, 1),
        "another key than that of Monday"
    );
    assert!(!now.keeps_earlier());
    running.is_open(&world, "rotated again");
    let next = running.back_up();
    assert_eq!(next.check_code.as_deref(), Some(code.as_str()));
}

#[test]
fn bkp_5_11_case_28_the_folder_the_list_and_the_record_of_now_stay() {
    let world = World::new("evidence");
    let monday = world.start().back_up();
    next_day(&world, "of the second day");
    let running = world.start();
    let tuesday = running.back_up();
    let stamps = "{\"an invented\":\"stamp\"}\n";
    support::rotating::backups::put(&world.rotating.computer.state, "stamps.jsonl", stamps.as_bytes());
    let now = support::configuration("04:00", "/mnt/another");
    support::rotating::backups::put(&world.configuration, "ornis.toml", now.as_bytes());
    let running = world.start();
    restored(&world, &running, &monday, world.sheet());
    let kept = running.backups.doors.kept.now();
    let known: Vec<_> = kept.here().map(|backup| backup.instant).collect();
    assert_eq!(known, [monday.instant, tuesday.instant]);
    assert_eq!(world.state("stamps.jsonl").as_deref(), Some(stamps.as_bytes()));
    let configuration = read(&world.configuration, "ornis.toml").expect("a file");
    let configuration = String::from_utf8(configuration).expect("a text");
    assert!(
        configuration.contains("/mnt/another"),
        "the folder of now: {configuration}"
    );
    assert!(
        configuration.contains("02:00"),
        "the rest is of the backup: {configuration}"
    );
}
