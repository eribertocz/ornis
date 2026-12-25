//! The passkeys that `ornis` knows (IDP-4.5, IDP-4.11), and the confirmation of an action (ACS-3.5).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_access::{
    Assignment, ConfirmationRequired, ConfirmedAction, FreshSignIn, People, Provider, Seen, Standing, confirms,
};
use ornis_findings::Code;
use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};
use support::{ISSUER, at, installation, invited, passkey, settle, subject};

fn seen(people: &mut People, name: &str, keys: &[(&str, u64)], now: u64) -> Seen {
    let observed: Vec<_> = keys.iter().map(|(key, created)| passkey(key, at(*created))).collect();
    people.passkeys_seen(&subject(name), &observed, at(now))
}

fn owed(people: &People, name: &str) -> Vec<String> {
    let person = people.person(&subject(name)).expect("a person");
    let pending = person.pending.clone().unwrap_or_default();
    assert!(pending.passkeys.is_empty() || pending.renews, "its sessions end too");
    pending.passkeys
}

#[test]
fn idp_4_5_who_has_an_open_link_is_in_no_group() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    people
        .invite(invited("new", Assignment::Reader), at(2))
        .expect("an invitation");
    let group = |people: &People, name: &str| people.person(&subject(name)).expect("a person").group();
    assert_eq!(group(&people, "new"), None);
    for name in ["new", "leo"] {
        people
            .open_registration(&subject(name), at(3), at(303))
            .expect("its link");
        assert_eq!(group(&people, name), None, "{name}");
    }
    let person = people.person(&subject("leo")).expect("leo");
    assert_eq!(
        (person.role, person.pending.as_ref().expect("owed").closes),
        (Assignment::Author, true)
    );
    assert!(seen(&mut people, "new", &[("new-key", 4)], 5).was_admitted);
    assert_eq!(group(&people, "new"), Some(Assignment::Reader));
}

/// Case 5o: a code used and no passkey made, by an invited person and by one with another passkey.
#[test]
fn idp_4_5_case_5o_without_a_passkey_the_role_is_back_only_with_another_one() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    people
        .invite(invited("new", Assignment::Reader), at(2))
        .expect("an invitation");
    for name in ["new", "leo"] {
        people
            .open_registration(&subject(name), at(3), at(303))
            .expect("its link");
        settle(&mut people);
        people.end_codes(at(302));
        assert_eq!(people.unsettled().count(), 0, "{name}: its code still lives");
        people.end_codes(at(303));
        let person = people.person(&subject(name)).expect("a person");
        assert!(
            person.pending.as_ref().is_some_and(|pending| pending.closes),
            "{name}: its sessions end"
        );
        assert_eq!(person.group(), None);
        settle(&mut people);
        people.end_codes(at(304));
        assert_eq!(people.unsettled().count(), 0, "{name}: once");
        people.close_registration(&subject(name));
    }
    let standing = |name: &str| people.person(&subject(name)).expect("a person").standing;
    assert_eq!(
        (standing("new"), standing("leo")),
        (Standing::Invited, Standing::Active)
    );
    // Without another passkey it stays without a group.
    people.passkeys_seen(&subject("leo"), &[], at(400));
    people
        .open_registration(&subject("leo"), at(401), at(701))
        .expect("its link");
    people.close_registration(&subject("leo"));
    assert_eq!(people.person(&subject("leo")).expect("leo").group(), None);
}

/// Case 5n: one made on the page of the provider, and two made during one link.
#[test]
fn idp_4_11_case_5n_a_passkey_that_ornis_does_not_know_is_removed() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    let own = seen(&mut people, "leo", &[("leo-key", 1), ("strange", 700)], 701);
    assert_eq!((own.was_admitted, own.unknown), (false, 1));
    assert_eq!(owed(&people, "leo"), ["strange"]);
    let person = people.person(&subject("leo")).expect("leo");
    assert!(person.knows("leo-key") && !person.knows("strange"));
    assert_eq!(person.group(), Some(Assignment::Author), "nobody is left outside");
    // It is told once, although the provider still lists it.
    assert_eq!(
        seen(&mut people, "leo", &[("leo-key", 1), ("strange", 700)], 702),
        Seen::default()
    );

    people
        .invite(invited("new", Assignment::Reader), at(710))
        .expect("an invitation");
    people
        .open_registration(&subject("new"), at(720), at(1020))
        .expect("its link");
    let two = seen(&mut people, "new", &[("one", 730), ("two", 731)], 732);
    assert_eq!((two.was_admitted, two.unknown), (false, 2));
    assert_eq!(owed(&people, "new"), ["one", "two"]);
    let person = people.person(&subject("new")).expect("new");
    assert!(
        person.admission.is_none() && person.group().is_none(),
        "its link is void"
    );
}

#[test]
fn idp_4_11_a_second_one_while_the_code_lives_takes_the_first_with_it() {
    let mut people = installation(&["ana"], &[]);
    people
        .invite(invited("new", Assignment::Reader), at(2))
        .expect("an invitation");
    people
        .open_registration(&subject("new"), at(3), at(303))
        .expect("its link");
    assert!(seen(&mut people, "new", &[("one", 4)], 5).was_admitted);
    settle(&mut people);
    assert_eq!(seen(&mut people, "new", &[("one", 4), ("two", 6)], 7).unknown, 2);
    assert_eq!(owed(&people, "new"), ["two", "one"]);
    assert_eq!(people.person(&subject("new")).expect("new").group(), None);
}

#[test]
fn idp_4_11_a_registration_admits_none_made_before_nor_after_it() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    let leo = subject("leo");
    people.open_registration(&leo, at(400), at(700)).expect("its link");
    assert!(!seen(&mut people, "leo", &[("leo-key", 1), ("early", 398)], 401).was_admitted);
    settle(&mut people);
    people.open_registration(&leo, at(400), at(700)).expect("its link");
    assert!(!seen(&mut people, "leo", &[("leo-key", 1), ("late", 701)], 702).was_admitted);
    settle(&mut people);
    people.open_registration(&leo, at(702), at(790)).expect("its link");
    let seen_late = seen(&mut people, "leo", &[("leo-key", 1), ("in-time", 790)], 5_000);
    assert!(
        seen_late.was_admitted,
        "made in time, and seen when ornis started again"
    );
    people.open_registration(&leo, at(800), at(1100)).expect("its link");
    people.extend_registration(&leo, at(1300)).expect("tried again");
    assert!(
        seen(
            &mut people,
            "leo",
            &[("leo-key", 1), ("in-time", 790), ("new", 1200)],
            1201
        )
        .was_admitted
    );
}

#[test]
fn acs_6_4_case_18_a_lost_passkey_goes_and_the_group_stays() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    let leo = subject("leo");
    people.open_second_passkey(&leo, at(400), at(700)).expect("its page");
    assert_eq!(people.person(&leo).expect("leo").group(), Some(Assignment::Author));
    assert!(seen(&mut people, "leo", &[("leo-key", 1), ("second", 401)], 402).was_admitted);
    settle(&mut people);
    assert!(people.remove_passkey(&leo, "never").is_err());
    people.remove_passkey(&leo, "leo-key").expect("removed");
    assert_eq!(owed(&people, "leo"), ["leo-key"]);
    let person = people.person(&leo).expect("leo");
    assert!(person.knows("second") && person.group() == Some(Assignment::Author));
    people.deactivate(&subject("leo")).expect("deactivated");
    assert!(people.open_second_passkey(&leo, at(800), at(900)).is_err());
    assert!(
        people.open_registration(&leo, at(800), at(900)).is_err(),
        "a closed door has no link"
    );
}

const PERSON: (&str, &str) = (ISSUER, "ana");

fn sign_in(instant: Option<SystemTime>, methods: Option<&[&str]>) -> FreshSignIn {
    FreshSignIn {
        issuer: ISSUER.to_owned(),
        subject: "ana".to_owned(),
        instant,
        methods: methods.map(|methods| methods.iter().map(|method| (*method).to_owned()).collect()),
    }
}

/// Cases 4 and 5: every action asks for the same.
#[test]
fn acs_3_5_case_4_a_sign_in_of_six_minutes_ago_confirms_nothing() {
    let now = at(1_000);
    let old = sign_in(Some(at(640)), Some(&["phr"]));
    for provider in [Provider::Bundled, Provider::Company] {
        assert_eq!(
            confirms(provider, &old, PERSON, at(600), now, false),
            Err(ConfirmationRequired)
        );
        let limit = sign_in(Some(at(700)), Some(&["phr"]));
        assert_eq!(confirms(provider, &limit, PERSON, at(600), now, false), Ok(()));
        let beyond = sign_in(Some(at(699)), Some(&["phr"]));
        assert_eq!(
            confirms(provider, &beyond, PERSON, at(600), now, false),
            Err(ConfirmationRequired)
        );
        let without = sign_in(None, Some(&["phr"]));
        assert_eq!(
            confirms(provider, &without, PERSON, at(600), now, false),
            Err(ConfirmationRequired)
        );
    }
    assert_eq!(ConfirmationRequired.code(), Code::ConfirmationRequired);
    let actions: BTreeSet<_> = ConfirmedAction::ALL.into_iter().collect();
    assert_eq!(actions.len(), 17);
}

/// Cases 5b and 5c: only a new sign-in with the passkey, after the order, of the same person.
#[test]
fn acs_3_5_case_5b_case_5c_only_a_new_sign_in_with_a_known_passkey_confirms() {
    let (asked, now) = (at(990), at(1_000));
    let confirmed = |sign_in: &FreshSignIn, unknown| confirms(Provider::Bundled, sign_in, PERSON, asked, now, unknown);
    let right = sign_in(Some(at(995)), Some(&["phr"]));
    assert_eq!(confirmed(&right, false), Ok(()));
    assert_eq!(
        confirmed(&right, true),
        Err(ConfirmationRequired),
        "a passkey that nobody knows"
    );
    for methods in [
        None,
        Some(&["otp"][..]),
        Some(&["otp", "phr"]),
        Some(&[]),
        Some(&["mfa"]),
    ] {
        assert!(
            confirmed(&sign_in(Some(at(995)), methods), false).is_err(),
            "{methods:?}"
        );
    }
    assert!(
        confirmed(&sign_in(Some(at(985)), Some(&["phr"])), false).is_err(),
        "before the order"
    );
    assert!(
        confirmed(&sign_in(Some(at(1_005)), Some(&["phr"])), false).is_err(),
        "not yet"
    );
    for (issuer, person) in [(ISSUER, "leo"), ("https://other.example", "ana")] {
        let other = FreshSignIn {
            issuer: issuer.to_owned(),
            subject: person.to_owned(),
            ..right.clone()
        };
        assert!(confirmed(&other, false).is_err(), "{issuer} {person}");
    }
}

#[test]
fn acs_3_5_a_company_provider_confirms_without_amr_or_with_a_strong_one() {
    let confirmed = |methods: Option<&[&str]>| {
        confirms(
            Provider::Company,
            &sign_in(Some(at(995)), methods),
            PERSON,
            at(990),
            at(1_000),
            false,
        )
        .is_ok()
    };
    assert!(confirmed(None) && confirmed(Some(&["pwd", "mfa"])) && confirmed(Some(&["hwk"])));
    assert!(!confirmed(Some(&["pwd"])) && !confirmed(Some(&[])) && !confirmed(Some(&["otp"])));
    let ahead = sign_in(Some(at(1_060)), None);
    assert!(confirms(Provider::Company, &ahead, PERSON, at(990), at(1_000), false).is_ok());
    let far = sign_in(Some(at(1_000) + Duration::from_secs(301)), None);
    assert!(confirms(Provider::Company, &far, PERSON, at(990), at(1_000), false).is_err());
}
