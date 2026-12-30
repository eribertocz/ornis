//! What a restore takes from the people of the backup again (BKP-5.6).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_access::{Assignment, People, Person, Taken};
use support::{installation, subject};

fn after(people: &People, taken: &[(&str, Taken)]) -> People {
    let taken: Vec<_> = taken
        .iter()
        .map(|(name, taken)| (subject(name), taken.clone()))
        .collect();
    let mut people = people.clone();
    people.take_again(&taken);
    people
}

fn person<'people>(people: &'people People, name: &str) -> &'people Person {
    people.person(&subject(name)).expect("one")
}

#[test]
fn bkp_5_6_what_was_taken_after_the_backup_is_taken_again() {
    let monday = installation(
        &["ana"],
        &[("leo", Assignment::AuthorAuditor), ("eva", Assignment::Author)],
    );
    let removed = after(&monday, &[("leo", Taken::Person)]);
    assert!(person(&removed, "leo").is_removed && person(&removed, "leo").pending.is_some());
    let closed = after(&monday, &[("leo", Taken::Entry)]);
    assert!(person(&closed, "leo").is_deactivated && person(&closed, "leo").group().is_none());
    let lowered = after(&monday, &[("leo", Taken::Role(Assignment::Reader))]);
    assert_eq!(person(&lowered, "leo").group(), Some(Assignment::Reader));
    assert!(person(&lowered, "leo").pending.as_ref().expect("owed").closes);
    let lost = after(&monday, &[("leo", Taken::Passkey("leo-key".into()))]);
    assert!(person(&lost, "leo").passkeys.is_empty());
    assert_eq!(
        person(&lost, "leo").pending.as_ref().expect("owed").passkeys,
        ["leo-key"]
    );
    for changed in [removed, closed, lowered, lost] {
        assert_eq!(person(&changed, "eva"), person(&monday, "eva"), "nobody else changes");
    }
}

/// A role that was given and lowered after the backup never gives anything that the backup does not have.
#[test]
fn bkp_5_6_nothing_that_the_backup_does_not_have_is_given() {
    let monday = installation(&["ana"], &[("leo", Assignment::Reader)]);
    let taken = [
        ("leo", Taken::Role(Assignment::Author)),
        ("leo", Taken::Passkey("made-on-tuesday".into())),
        ("who-came-on-tuesday", Taken::Person),
    ];
    assert_eq!(after(&monday, &taken), monday);
}

/// Case 31, the roles: what holds at the end counts, and no more than the backup has.
#[test]
fn bkp_5_12_case_31_a_role_is_what_the_backup_and_the_last_change_have_in_common() {
    use Assignment::{Administrator, Auditor, Author, AuthorAuditor, Reader, ReaderAuditor};
    for (then, now, left) in [
        (Administrator, Author, Author),
        (Author, Administrator, Author),
        (AuthorAuditor, Reader, Reader),
        (Author, ReaderAuditor, Reader),
        (AuthorAuditor, Auditor, Auditor),
        (Author, AuthorAuditor, Author),
    ] {
        let mut people = installation(&["ana"], &[("leo", Author)]);
        people.change_role(&subject("leo"), then).expect("changed");
        support::settle(&mut people);
        let taken = after(&people, &[("leo", Taken::Role(now))]);
        assert_eq!(person(&taken, "leo").group(), Some(left), "{then} and {now}");
    }
    // With nothing in common the person has no right until somebody says which.
    let people = installation(&["ana"], &[("leo", Author)]);
    let taken = after(&people, &[("leo", Taken::Role(Auditor))]);
    assert_eq!(person(&taken, "leo").group(), None);
}

/// Case 18: A, the only administrator of Monday, was removed on Tuesday by B, whom it had named.
#[test]
fn bkp_5_6_and_acs_3_1_case_18_without_an_administrator_another_one_is_named() {
    let monday = installation(
        &["ana"],
        &[("leo", Assignment::ReaderAuditor), ("eva", Assignment::Reader)],
    );
    let mut people = after(&monday, &[("ana", Taken::Person), ("eva", Taken::Entry)]);
    assert_eq!(people.active_administrators(), 0);
    for nobody in ["ana", "eva", "who-never-was"] {
        assert!(!people.name_after_restore(&subject(nobody)), "{nobody}");
    }
    assert_eq!(people.active_administrators(), 0);
    assert!(people.name_after_restore(&subject("leo")));
    assert_eq!(people.active_administrators(), 1);
    assert_eq!(person(&people, "leo").role, Assignment::AdministratorAuditor);
}
