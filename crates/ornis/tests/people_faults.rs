//! The changes of the people with the provider failing at any call and the power cut at any write (ARC-2.3,
//! ARC-4.4, ACS-4.1): nobody ever has a right more than before nor than after, and what was asked is finished.
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

#[path = "support/people.rs"]
mod support;

use ornis::identity::PeopleError;
use ornis_access::{Assignment, ConfirmedAction, ProductRole};
use ornis_durable::Fault;
use ornis_identity::{IdentityProvider, ProviderFault};
use std::time::Duration;
use support::{Running, World, subject};

/// What an administrator does to `leo`.
#[derive(Clone, Copy, Debug)]
enum Change {
    Role(Assignment),
    Deactivate,
    Remove,
    LosePasskey,
}

/// `leo`, with the role `old`, two passkeys and an open session.
fn world(old: Assignment) -> (World, Running) {
    let is_administrator = old.holds(ProductRole::Administrator);
    let first = if is_administrator { Assignment::Reader } else { old };
    let (world, mut running) = World::with(&["ana"], &[("leo", first)]);
    let leo = subject("leo");
    if is_administrator {
        let asker = running.confirmed("ana", ConfirmedAction::NameAdministrator, "leo");
        running.people.change_role(&asker, &leo, old).expect("named");
    }
    running.people.second_passkey(&leo).expect("its page");
    let own = world.provider.passkeys(&leo).expect("its passkeys")[0]
        .identifier
        .clone();
    assert!(world.provider.sign_in(&leo, &own));
    world.provider.add_passkey(&leo).expect("its second passkey");
    running.look();
    assert_eq!(running.person("leo").passkeys.len(), 2);
    (world, running)
}

fn asker(running: &Running, change: Change, old: Assignment) -> ornis::identity::Asker {
    let was = old.holds(ProductRole::Administrator);
    let action = match change {
        Change::Role(new) if new.holds(ProductRole::Administrator) && !was => ConfirmedAction::NameAdministrator,
        Change::Role(new) if was && !new.holds(ProductRole::Administrator) => ConfirmedAction::LowerAdministrator,
        Change::Deactivate | Change::Remove if was => ConfirmedAction::RemoveAdministrator,
        _ => return Running::signed_in("ana"),
    };
    running.confirmed("ana", action, "leo")
}

fn ask(running: &Running, change: Change, asker: &ornis::identity::Asker) -> Result<(), PeopleError> {
    let leo = subject("leo");
    match change {
        Change::Role(role) => running.people.change_role(asker, &leo, role),
        Change::Deactivate => running.people.deactivate(asker, &leo),
        Change::Remove => running.people.remove(asker, &leo),
        Change::LosePasskey => {
            let lost = running.person("leo").passkeys[0].identifier.clone();
            running.people.remove_passkey(asker, &leo, &lost)
        }
    }
}

/// The scopes of `leo` once the change is done.
fn expected(change: Change, old: Assignment) -> Option<String> {
    match change {
        Change::Role(new) => Some(new.scopes_claim()),
        Change::LosePasskey => Some(old.scopes_claim()),
        Change::Deactivate | Change::Remove => None,
    }
}

/// Whether what `leo` could do since the change began is only what it could do before, nothing, or what it may
/// do once the change is done; and whether, when it `is_done`, what it could do before never came back.
fn never_more(steps: &[Option<String>], before: &Option<String>, done: &Option<String>, is_done: bool) -> bool {
    let first_other = steps.iter().position(|now| now != before).unwrap_or(steps.len());
    let came_back = steps[first_other..].iter().any(|now| now == before && before != done);
    let known = |now: &Option<String>| now.is_none() || now == before || now == done;
    steps.iter().all(known) && !(is_done && came_back)
}

const CHANGES: [Change; 5] = [
    Change::Role(Assignment::Reader),
    Change::Role(Assignment::Auditor),
    Change::Deactivate,
    Change::Remove,
    Change::LosePasskey,
];

/// Case 10b, with the provider failing before, after and from each of its calls.
#[test]
fn arc_4_4_acs_4_1_case_10b_a_provider_that_fails_at_any_call_ends_in_the_change() {
    let mut faults = 0;
    for old in [Assignment::Administrator, Assignment::AuthorAuditor] {
        for change in CHANGES {
            for fault in [ProviderFault::Before, ProviderFault::After, ProviderFault::Dead] {
                for call in 1..40 {
                    let (world, mut running) = world(old);
                    let leo = subject("leo");
                    let (begun, told) = (world.provider.history(&leo).len(), world.provider.told(&leo));
                    let asker = asker(&running, change, old);
                    world.provider.fail_at(call, fault);
                    let asked = ask(&running, change, &asker);
                    let was_met = world.provider.calls() >= call;
                    world.provider.repair();
                    let name = format!("{old} {change:?} {fault:?} at {call}: {asked:?}");
                    // What was refused changed nothing; what was not is finished by the watch, whatever failed.
                    running.look();
                    let before = Some(old.scopes_claim());
                    let after = if asked.is_ok() {
                        expected(change, old)
                    } else {
                        before.clone()
                    };
                    assert_eq!(world.scopes("leo"), after, "{name}");
                    let steps = world.provider.history(&leo)[begun..].to_vec();
                    assert!(
                        never_more(&steps, &before, &expected(change, old), asked.is_ok()),
                        "{name}: {steps:?}"
                    );
                    assert!(running.person("leo").pending.is_none(), "{name}");
                    if asked.is_ok() {
                        assert_eq!(world.provider.open(&leo), (0, 0), "{name}: nothing stays open");
                        assert!(world.provider.told(&leo) > told, "{name}: each module hears it");
                    }
                    faults += usize::from(was_met);
                    if !was_met {
                        break;
                    }
                }
            }
        }
    }
    assert!(faults > 150, "{faults} calls failed");
}

/// The power cut at each write of the state folder, and `ornis` started again.
#[test]
fn arc_2_3_prc_7_2_a_power_cut_at_any_write_leaves_the_change_done_or_never_begun() {
    let mut cuts = 0;
    for old in [Assignment::Administrator, Assignment::AuthorAuditor] {
        for change in CHANGES {
            for bytes in [0, 50] {
                for call in 0..80 {
                    let (world, running) = world(old);
                    let leo = subject("leo");
                    let begun = world.provider.history(&leo).len();
                    let asker = asker(&running, change, old);
                    let calls = ornis_calls(&world);
                    world.state.fault_at(call, Fault::CutAfter(bytes));
                    let asked = ask(&running, change, &asker);
                    let was_met = ornis_calls(&world) > calls + call;
                    drop(running);
                    world.state.start_again();
                    let mut running = world.start();
                    running.look();
                    let name = format!("{old} {change:?} {bytes} bytes at {call}: {asked:?}");
                    let (before, done) = (Some(old.scopes_claim()), expected(change, old));
                    let after = world.scopes("leo");
                    assert!(after == before || after == done, "{name}: {after:?}");
                    if asked.is_ok() {
                        assert_eq!(after, done, "{name}");
                    }
                    let steps = world.provider.history(&leo)[begun..].to_vec();
                    assert!(never_more(&steps, &before, &done, after == done), "{name}: {steps:?}");
                    let person = running.person("leo");
                    assert!(person.pending.is_none(), "{name}");
                    let group = person.group().map(Assignment::scopes_claim);
                    assert_eq!(group, after, "{name}: the record and the provider say the same");
                    // Nothing is left that stops the next change.
                    let asker = running.confirmed("ana", ConfirmedAction::RotateKeys, "leo");
                    drop(asker);
                    running.invite("Elena", Assignment::Reader);
                    cuts += usize::from(was_met);
                    if !was_met {
                        break;
                    }
                }
            }
        }
    }
    assert!(cuts > 100, "{cuts} writes were cut");
}

fn ornis_calls(world: &World) -> usize {
    world.state.calls()
}

/// The power cut at each write while an invited person registers: its passkey is never taken for one that nobody
/// expected, its link is used once, and it can always go on, or be invited again.
#[test]
fn arc_4_4_idp_4_11_a_power_cut_while_a_person_registers_leaves_nobody_outside() {
    let mut cuts = 0;
    for call in 0..40 {
        for away in [Duration::ZERO, Duration::from_secs(3_600)] {
            let (world, running) = World::with(&["ana"], &[]);
            let invitation = running.invite("Elena", Assignment::Reader);
            let (person, calls) = (invitation.subject.clone(), world.state.calls());
            world.state.fault_at(call, Fault::CutAfter(30));
            let used = running.people.use_link(invitation.link.expose(), support::SOURCE);
            let code = used
                .as_ref()
                .ok()
                .and_then(|used| used.page.as_ref()?.as_ref().ok())
                .map(|page| support::code_of(page.expose()));
            let made = code
                .filter(|code| world.provider.use_code(code))
                .and_then(|_| world.provider.add_passkey(&person));
            if let Ok(used) = &used {
                let _seen = running.people.progress(used.cookie.expose());
            }
            let was_met = world.state.calls() > calls + call;
            drop(running);
            world.state.start_again();
            world.clock.advance(away);
            let mut running = world.start();
            running.look();
            running.look();
            let again = running.people.use_link(invitation.link.expose(), support::SOURCE);
            assert!(used.is_err() || again.is_err(), "at {call}: used twice");
            if let Some(passkey) = made {
                assert_eq!(
                    world.scopes(person.as_str()),
                    Some(Assignment::Reader.scopes_claim()),
                    "at {call}"
                );
                assert!(
                    world.provider.sign_in(&person, &passkey),
                    "at {call}: its passkey is still there"
                );
            } else {
                assert_eq!(world.scopes(person.as_str()), None, "at {call}");
                assert!(
                    running.people.invite_again(&Running::signed_in("ana"), &person).is_ok(),
                    "at {call}"
                );
            }
            cuts += usize::from(was_met);
        }
    }
    assert!(cuts > 10, "{cuts} writes were cut");
}

/// Case 10c of `access.md`: deactivated with `ornis` ended by force, and then activated.
#[test]
fn acs_4_1_case_10c_after_an_activation_no_refresh_token_of_before_works() {
    for call in 1..20 {
        let (world, running) = world(Assignment::Author);
        let leo = subject("leo");
        let ana = Running::signed_in("ana");
        world.provider.fail_at(call, ProviderFault::Dead);
        let asked = running.people.deactivate(&ana, &leo);
        drop(running);
        world.provider.repair();
        let mut running = world.start();
        running.look();
        if asked.is_ok() {
            running.people.activate(&ana, &leo).expect("activated");
            assert_eq!(world.provider.open(&leo), (0, 0), "at {call}");
            assert_eq!(
                world.scopes("leo"),
                Some(Assignment::Author.scopes_claim()),
                "at {call}"
            );
        }
    }
}

/// A provider that does not answer: what was decided holds, and what it has to be told waits (ACS-4.1).
#[test]
fn acs_4_1_a_provider_that_is_silent_for_an_hour_is_told_when_it_answers() {
    let (world, mut running) = world(Assignment::Author);
    let leo = subject("leo");
    world.provider.fail_at(3, ProviderFault::Dead);
    running
        .people
        .change_role(&Running::signed_in("ana"), &leo, Assignment::Reader)
        .expect("decided");
    assert_eq!(running.person("leo").role, Assignment::Reader);
    for _ in 0..60 {
        world.clock.advance(Duration::from_secs(60));
        running.look();
    }
    assert!(running.person("leo").pending.is_some());
    world.provider.repair();
    running.look();
    assert_eq!(world.scopes("leo"), Some(Assignment::Reader.scopes_claim()));
    assert!(running.person("leo").pending.is_none());
}
