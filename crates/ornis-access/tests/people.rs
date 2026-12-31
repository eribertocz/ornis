//! The people and their administrators (ACS-2.2, ACS-3, ACS-6).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_access::{Asked, Assignment, Invited, People, ProductRole, Refused, Standing, user_name};
use ornis_findings::Code;
use std::time::Duration;
use support::{ISSUER, at, installation, invited, passkey, register, settle, subject};

const DAY: u64 = 24 * 60 * 60;

/// Case 1: the only administrator is never removed, lowered nor deactivated.
#[test]
fn acs_3_1_case_1_the_only_administrator_stays() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Reader)]);
    let before = people.clone();
    let ana = subject("ana");
    assert_eq!(people.remove(&ana), Err(Refused::LastAdministrator));
    assert_eq!(
        people.change_role(&ana, Assignment::Author),
        Err(Refused::LastAdministrator)
    );
    assert_eq!(
        people.change_role(&ana, Assignment::Auditor),
        Err(Refused::LastAdministrator)
    );
    assert_eq!(people.deactivate(&ana), Err(Refused::LastAdministrator));
    assert_eq!(people.remove_passkey(&ana, "ana-key"), Err(Refused::LastAdministrator));
    assert_eq!(people, before);
    assert_eq!(Refused::LastAdministrator.code(), Some(Code::LastAdministrator));
    // With Auditor it is still an administrator.
    assert_eq!(
        people.change_role(&ana, Assignment::AdministratorAuditor),
        Ok(Assignment::Administrator)
    );
}

/// Case 2: two administrators lower each other; the lock puts one change after the other.
#[test]
fn acs_3_2_case_2_one_of_two_that_lower_each_other_is_refused() {
    let mut people = installation(&["ana", "leo"], &[]);
    assert_eq!(people.active_administrators(), 2);
    assert!(people.change_role(&subject("leo"), Assignment::Reader).is_ok());
    assert_eq!(
        people.change_role(&subject("ana"), Assignment::Reader),
        Err(Refused::LastAdministrator)
    );
}

/// Case 3: without a passkey an administrator does not count.
#[test]
fn acs_3_1_case_3_an_administrator_without_a_passkey_is_not_active() {
    let mut people = installation(&["ana", "leo"], &[]);
    people.passkeys_seen(&subject("leo"), &[], at(10));
    assert_eq!(people.active_administrators(), 1);
    assert_eq!(people.deactivate(&subject("ana")), Err(Refused::LastAdministrator));
}

/// A registration that a deactivation ended: with another passkey the person is as before, once activated.
#[test]
fn idp_4_5_acs_3_1_who_was_deactivated_during_a_registration_is_not_left_between() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    let leo = subject("leo");
    people
        .open_registration(&leo, at(10), at(310))
        .expect("another passkey");
    settle(&mut people);
    people.deactivate(&leo).expect("deactivated");
    settle(&mut people);
    people.activate(&leo).expect("activated");
    assert_eq!(people.person(&leo).expect("leo").group(), Some(Assignment::Author));
}

/// Case 7: more than five.
#[test]
fn acs_3_3_case_7_one_and_more_than_five_administrators_ask_for_an_action() {
    let mut people = installation(&["ana"], &[]);
    assert!(!people.asked(at(2)).contains(&Asked::SecondAdministrator), "alone");
    people = installation(&["ana"], &[("leo", Assignment::Reader)]);
    assert!(people.asked(at(2)).contains(&Asked::SecondAdministrator));
    people.want_one_administrator();
    assert!(!people.asked(at(2)).contains(&Asked::SecondAdministrator) && people.wants_one_administrator());
    people.want_second_administrator();
    assert!(people.asked(at(2)).contains(&Asked::SecondAdministrator) && !people.wants_one_administrator());
    let five = installation(&["a", "b", "c", "d", "e"], &[]);
    assert!(
        !five
            .asked(at(2))
            .iter()
            .any(|asked| matches!(asked, Asked::ManyAdministrators(_)))
    );
    let six = installation(&["a", "b", "c", "d", "e", "f"], &[]);
    assert!(six.asked(at(2)).contains(&Asked::ManyAdministrators(6)));
}

#[test]
fn acs_3_4_nothing_in_the_document_tells_one_administrator_from_another() {
    let mut people = installation(&["ana", "leo"], &[]);
    let person = |people: &People, name: &str| {
        let mut person = people.person(&subject(name)).expect("a person").clone();
        (person.subject, person.name) = (subject("x"), "x".to_owned());
        // What only its own passkey tells.
        (person.passkeys, person.admission) = (Vec::new(), None);
        person.user_name = "x".to_owned();
        person
    };
    assert_eq!(person(&people, "ana"), person(&people, "leo"));
    // The first one is lowered by the second as any other.
    assert!(people.change_role(&subject("ana"), Assignment::Reader).is_ok());
}

#[test]
fn acs_3_6_handing_over_is_two_steps_and_the_opposite_order_is_impossible() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Author)]);
    let (ana, leo) = (subject("ana"), subject("leo"));
    assert_eq!(
        people.change_role(&ana, Assignment::Reader),
        Err(Refused::LastAdministrator)
    );
    assert_eq!(
        people.change_role(&leo, Assignment::Administrator),
        Ok(Assignment::Author)
    );
    assert_eq!(
        people.change_role(&ana, Assignment::Reader),
        Ok(Assignment::Administrator)
    );
    assert_eq!(people.active_administrators(), 1);
}

#[test]
fn acs_3_8_the_review_and_an_absent_administrator_are_asked_for() {
    let mut people = installation(&["ana", "leo"], &[]);
    let days = |days: u64| at(1 + days * DAY);
    assert!(
        !people
            .asked(days(89))
            .contains(&Asked::AbsentAdministrator(subject("leo")))
    );
    people.signed_in(&subject("ana"), days(80));
    let asked = people.asked(days(90));
    assert!(asked.contains(&Asked::AbsentAdministrator(subject("leo"))));
    assert!(!asked.contains(&Asked::AbsentAdministrator(subject("ana"))));
    assert!(!people.asked(days(181)).contains(&Asked::Review));
    assert!(people.asked(days(182)).contains(&Asked::Review));
    people.review(days(182));
    assert!(!people.asked(days(182 + 181)).contains(&Asked::Review));
    assert!(people.asked(days(182 + 182)).contains(&Asked::Review));
}

/// Case 13: an invitation never carries Administrator, and one is named only after it entered.
#[test]
fn acs_2_2_case_13_an_invitation_carries_any_role_but_administrator() {
    let mut people = installation(&["ana"], &[]);
    for role in Assignment::ALL {
        let is_refused = role.holds(ProductRole::Administrator);
        let name = format!("person-{role}");
        let done = people.invite(invited(&name, role), at(2));
        assert_eq!(done, if is_refused { Err(Refused::Role) } else { Ok(()) }, "{role}");
    }
    let reader = subject("person-reader");
    assert_eq!(
        people.change_role(&reader, Assignment::Administrator),
        Err(Refused::Role),
        "before it signed in"
    );
    register(&mut people, "person-reader", at(3));
    assert!(people.change_role(&reader, Assignment::Administrator).is_ok());
}

/// Case 16: who was removed keeps its name for the record, and its subject is not used again.
#[test]
fn acs_1_3_acs_6_3_case_16_a_subject_is_never_used_again() {
    let mut people = installation(&["ana"], &[("leo", Assignment::Reader)]);
    people.remove(&subject("leo")).expect("removed");
    settle(&mut people);
    assert_eq!(
        people.invite(invited("leo", Assignment::Reader), at(9)),
        Err(Refused::Subject)
    );
    let again = Invited {
        subject: subject("leo-2"),
        ..invited("leo", Assignment::Reader)
    };
    assert_eq!(people.invite(again, at(9)), Ok(()));
    let removed = people.person(&subject("leo")).expect("it is still there");
    assert!(removed.is_removed && removed.name == "leo" && removed.mail.is_none());
    assert_eq!(people.present().count(), 2);
    assert_eq!(
        people.change_role(&subject("leo"), Assignment::Author),
        Err(Refused::Person)
    );
    assert_eq!(people.activate(&subject("leo")), Err(Refused::Person));
}

/// Cases 19 and 20: an administrator who registers again waits for another one, who confirms it.
#[test]
fn acs_6_5_case_19_an_administrator_who_registers_again_waits_for_another() {
    let mut people = installation(&["ana", "leo"], &[]);
    let (ana, leo) = (subject("ana"), subject("leo"));
    people.open_registration(&leo, at(10), at(310)).expect("its link");
    assert_eq!(people.person(&leo).expect("leo").group(), None);
    let both = [passkey("leo-key", at(1)), passkey("leo-new", at(20))];
    assert!(people.passkeys_seen(&leo, &both, at(21)).was_admitted);
    let person = people.person(&leo).expect("leo");
    assert!(person.waits && person.group().is_none() && !person.holds(ProductRole::Administrator));
    assert!(people.asked(at(22)).contains(&Asked::WaitingAdministrator(leo.clone())));
    assert_eq!(
        people.confirm_administrator(&leo, &leo),
        Err(Refused::Person),
        "by itself"
    );
    assert_eq!(people.confirm_administrator(&leo, &ana), Ok(()));
    let person = people.person(&leo).expect("leo");
    assert_eq!(person.group(), Some(Assignment::Administrator));
    // A deactivation in the middle does not confirm it.
    people.open_registration(&leo, at(30), at(330)).expect("its link");
    let three = [
        passkey("leo-key", at(1)),
        passkey("leo-new", at(20)),
        passkey("leo-3", at(31)),
    ];
    people.passkeys_seen(&leo, &three, at(32));
    people.deactivate(&leo).expect("deactivated");
    people.activate(&leo).expect("activated");
    assert_eq!(people.person(&leo).expect("leo").group(), None);
}

#[test]
fn acs_6_5_case_20_after_a_change_of_address_who_confirmed_it_keeps_the_role() {
    let mut people = installation(&["ana", "leo"], &[]);
    let (ana, leo) = (subject("ana"), subject("leo"));
    people.change_address("https://id.example.org", ana.clone());
    assert_eq!(people.active_administrators(), 0, "no passkey works at the new address");
    let register_again = |people: &mut People, name: &str| {
        people
            .open_registration(&subject(name), at(10), at(310))
            .expect("its link");
        let observed = [
            passkey(&format!("{name}-key"), at(1)),
            passkey(&format!("{name}-new"), at(12)),
        ];
        assert!(people.passkeys_seen(&subject(name), &observed, at(13)).was_admitted);
    };
    register_again(&mut people, "leo");
    register_again(&mut people, "ana");
    assert!(!people.person(&ana).expect("ana").waits, "it confirmed the change");
    assert!(!people.person(&leo).expect("leo").waits, "nobody else was active");
    let mut other = installation(&["ana", "leo"], &[]);
    other.change_address("https://id.example.org", ana.clone());
    register_again(&mut other, "ana");
    register_again(&mut other, "leo");
    assert!(other.person(&leo).expect("leo").waits);
    assert_eq!(other.confirm_administrator(&leo, &ana), Ok(()));
    assert_eq!(other.active_administrators(), 2);
}

/// Case 17e: two persons with one name, and a name in another alphabet.
#[test]
fn acs_6_6_case_17e_ornis_makes_the_user_name() {
    let used = ["elena.paz", "elena.paz.2", "person"];
    let is_used = |name: &str| used.contains(&name);
    assert_eq!(user_name("Elena Paz", is_used), "elena.paz.3");
    assert_eq!(user_name("  José   Ñúñez-Gómez ", is_used), "jose.nunezgomez");
    assert_eq!(user_name("Мария Иванова", is_used), "person.2");
    assert_eq!(user_name("山田", |_| false), "person");
    assert_eq!(user_name("…", |_| false), "person");
    let long = user_name(&"a".repeat(99), |_| false);
    assert_eq!(long.len(), 32);
    let form = |name: String| {
        name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
            && !name.starts_with('.')
            && !name.ends_with('.')
    };
    assert!(form(user_name(&format!("{} b", "a".repeat(31)), |_| false)));
}

#[test]
fn acs_6_2_a_mail_address_that_no_provider_takes_is_refused() {
    let with = |mail: &str| {
        let person = Invited {
            mail: Some(mail.to_owned()),
            ..invited("leo", Assignment::Reader)
        };
        installation(&["ana"], &[]).invite(person, at(2))
    };
    for mail in ["leo@example.com", "leo.o'neil+ornis@mail.example.co"] {
        assert_eq!(with(mail), Ok(()), "{mail}");
    }
    let long = format!("{}@example.com", "a".repeat(65));
    let wrong = [
        "",
        "leo",
        "leo@",
        "@example.com",
        "leo@example",
        "a@b@example.com",
        "leo @example.com",
        ".leo@example.com",
        "leo..x@example.com",
        "leo@-a.com",
        "leo@example..com",
        "<leo@example.com>",
        "leo@example.com\r\nBcc: x@y.com",
        "le\u{f3}@example.com",
        long.as_str(),
    ];
    for mail in wrong {
        assert_eq!(with(mail), Err(Refused::Mail), "{mail:?}");
    }
}

#[test]
fn acs_6_2_the_name_is_required_and_is_a_text() {
    let mut people = installation(&["ana"], &[]);
    for name in ["", "   ", "a\nb", "\u{0}", &"x".repeat(101)] {
        let one = Invited {
            name: name.to_owned(),
            ..invited("new", Assignment::Reader)
        };
        assert_eq!(people.invite(one, at(2)), Err(Refused::Name), "{name:?}");
    }
    let one = Invited {
        name: " Elena Paz ".to_owned(),
        ..invited("new", Assignment::Reader)
    };
    assert_eq!(people.invite(one, at(2)), Ok(()));
    let person = people.person(&subject("new")).expect("new");
    assert_eq!(
        (person.name.as_str(), person.standing),
        ("Elena Paz", Standing::Invited)
    );
}

/// Every order of a walk of random changes, two at once included since the lock orders them, leaves an active
/// administrator (ACS-3.1). The passkeys that a provider loses by itself are not a change of `ornis`.
#[test]
fn acs_3_1_no_order_of_changes_leaves_zero_active_administrators() {
    const NAMES: [&str; 4] = ["ana", "leo", "mia", "tom"];
    let mut random = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move |limit: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        usize::try_from(random % limit as u64).expect("small")
    };
    let (mut done, mut refused) = (0, 0);
    for _ in 0..600 {
        let mut people = installation(
            &NAMES[..2],
            &[(NAMES[2], Assignment::Author), (NAMES[3], Assignment::Reader)],
        );
        for step in 0..60_u64 {
            let (one, other) = (subject(NAMES[next(4)]), subject(NAMES[next(4)]));
            let now = at(100 + step * 400);
            let identifier = format!("key-{step}");
            let mut listed: Vec<_> = people
                .person(&one)
                .map(|person| {
                    person
                        .passkeys
                        .iter()
                        .map(|known| passkey(&known.identifier, at(0)))
                        .collect()
                })
                .unwrap_or_default();
            let change = match next(9) {
                0 => people.change_role(&one, Assignment::ALL[next(7)]).map(drop),
                1 => people.deactivate(&one),
                2 => people.activate(&one),
                3 if next(4) == 0 => people.remove(&one),
                4 => {
                    let first = listed.first().map(|known| known.identifier.clone()).unwrap_or_default();
                    people.remove_passkey(&one, &first)
                }
                5 => people.open_registration(&one, now, now + Duration::from_secs(300)),
                6 => {
                    listed.push(passkey(&identifier, now));
                    people.passkeys_seen(&one, &listed, now);
                    Ok(())
                }
                7 => {
                    people.close_registration(&one);
                    Ok(())
                }
                _ => people.confirm_administrator(&one, &other),
            };
            if change.is_ok() {
                done += 1
            } else {
                refused += 1
            }
            assert!(people.active_administrators() > 0, "step {step}");
            if next(2) == 0 {
                settle(&mut people);
            }
        }
    }
    assert!(done > 5_000 && refused > 5_000, "{done} {refused}");
}

/// The document is what the disk keeps (ARC-2.5).
#[test]
fn acs_1_10_the_document_reads_what_it_wrote() {
    let mut people = installation(&["ana"], &[("leo", Assignment::ReaderAuditor)]);
    people
        .open_registration(&subject("leo"), at(5), at(305))
        .expect("its link");
    let text = serde_json::to_string(&people).expect("a document");
    assert_eq!(serde_json::from_str::<People>(&text).expect("the same"), people);
    assert!(text.contains(ISSUER) && text.contains("\"role\":\"reader-auditor\""));
}
