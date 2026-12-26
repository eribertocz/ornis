//! The provider against the record (ACS-1.10), and the roles of a company (ACS-2.3, ACS-5).
#![allow(clippy::expect_used, reason = "a test file: a failed expectation is a failed test")]

mod support;

use ornis_access::{
    Assignment, Clients, Difference, LastAdministrator, Mapping, NotInGroup, ObservedGroup, ObservedPerson,
    ObservedScopes, People, ProductRole, Scope, bound_in_minutes, differing_groups, differing_people, may_enter,
};
use ornis_findings::Code;
use std::collections::BTreeMap;
use support::{at, installation, invited, settle, subject};

/// Three clients: one that asks for little, one that asks for what only some roles have, and that of the console.
fn clients() -> Clients {
    use Scope::{Admin, Discover, Operate, Query};
    let clients = [
        ("ceyx", vec![Discover, Query]),
        ("manager", vec![Operate, Admin]),
        ("ornis-console", vec![]),
    ];
    Clients::new(clients.map(|(client, scopes)| (client.to_owned(), scopes)))
}

/// The scopes that the token of each client carries for `role`.
fn scopes(role: Option<Assignment>) -> BTreeMap<String, Option<ObservedScopes>> {
    let clients = clients();
    let carried = |client: &String| {
        let claim = clients.scopes(client, role?);
        Some(claim.map_or(ObservedScopes::Absent, ObservedScopes::Text))
    };
    let identifiers = clients.identifiers();
    identifiers
        .iter()
        .map(|client| (client.clone(), carried(client)))
        .collect()
}

fn observed(name: &str, role: Option<Assignment>) -> ObservedPerson {
    ObservedPerson {
        subject: subject(name),
        is_deactivated: false,
        is_provider_administrator: false,
        has_own_scopes: false,
        groups: role.map(Assignment::group).into_iter().collect(),
        scopes: scopes(role),
    }
}

fn whole() -> (People, Vec<ObservedPerson>) {
    let people = installation(&["ana"], &[("leo", Assignment::Author)]);
    let observed = vec![
        observed("ana", Some(Assignment::Administrator)),
        observed("leo", Some(Assignment::Author)),
        ObservedPerson {
            is_deactivated: true,
            ..observed("setup", None)
        },
    ];
    (people, observed)
}

fn differences(people: &People, observed: &[ObservedPerson]) -> Vec<Difference> {
    differing_people(people, (observed, &clients()), &[subject("setup")])
}

fn person(name: &str) -> Difference {
    Difference::Person(subject(name), Some(name.to_owned()))
}

/// Case 9f: told, and it still differs. It is a difference until the provider agrees, and nobody counts on it.
#[test]
fn acs_1_10_acs_3_1_case_9f_what_cannot_be_corrected_is_a_difference_too() {
    let (mut people, right) = whole();
    let leo = subject("leo");
    people.change_role(&leo, Assignment::Reader).expect("changed");
    assert_eq!(differences(&people, &right), [], "it is being told");
    people.differs(&leo, true);
    let mut out = right.clone();
    out[1].groups.clear();
    out[1].has_own_scopes = true;
    out[1].scopes = scopes(None);
    assert_eq!(differences(&people, &out), [person("leo")]);
    assert!(!may_enter(&out[1], &clients()));
    out[1].has_own_scopes = false;
    assert!(may_enter(&out[1], &clients()));
    out[1].is_provider_administrator = true;
    assert!(!may_enter(&out[1], &clients()));
    assert!(may_enter(&right[1], &clients()));
    // Told at last.
    settle(&mut people);
    assert!(!people.person(&leo).expect("leo").differs);

    let mut two = installation(&["ana", "leo"], &[]);
    two.tell_again(&leo).expect("told again");
    two.differs(&leo, true);
    assert_eq!(two.active_administrators(), 1, "it is in no group");
    assert!(two.change_role(&subject("ana"), Assignment::Reader).is_err());
}

/// Case 9e, and each of the other ways to change a person outside `ornis`.
#[test]
fn acs_1_10_idp_4_9_case_9e_every_change_outside_ornis_is_a_difference() {
    let (people, right) = whole();
    assert_eq!(differences(&people, &right), []);
    let leo = |change: &dyn Fn(&mut ObservedPerson)| {
        let mut observed = right.clone();
        change(&mut observed[1]);
        differences(&people, &observed)
    };
    let carries = |one: &mut ObservedPerson, client: &str, scopes| drop(one.scopes.insert(client.to_owned(), scopes));
    let text = |scopes: &str| Some(ObservedScopes::Text(scopes.to_owned()));
    let changes: [&dyn Fn(&mut ObservedPerson); 11] = [
        &|one| one.groups.push("ornis-reader".to_owned()),
        &|one| one.groups = vec!["ornis-administrator".to_owned()],
        &|one| one.groups.clear(),
        // More, less and another form in one client alone, and something in one where the role has nothing.
        &|one| carries(one, "ceyx", text("accipiter:discover accipiter:query accipiter:export")),
        &|one| carries(one, "ceyx", Some(ObservedScopes::Other)),
        &|one| carries(one, "ceyx", Some(ObservedScopes::Absent)),
        &|one| carries(one, "ceyx", None),
        &|one| carries(one, "manager", text("accipiter:admin")),
        &|one| one.is_deactivated = true,
        &|one| one.is_provider_administrator = true,
        &|one| one.has_own_scopes = true,
    ];
    for (number, change) in changes.iter().enumerate() {
        assert_eq!(leo(change), [person("leo")], "change {number}");
    }
    // A group of another tool gives nothing and is no difference (ACS-1.6).
    assert_eq!(leo(&|one| one.groups.push("finance-admin".to_owned())), []);
}

#[test]
fn acs_1_10_a_person_too_many_or_too_few_is_a_difference() {
    let (mut people, right) = whole();
    let mut more = right.clone();
    more.push(observed("stranger", None));
    assert_eq!(
        differences(&people, &more),
        [Difference::Person(subject("stranger"), None)]
    );
    assert_eq!(differences(&people, &right[..1]), [person("leo")]);
    // What the provider still has to be told is no difference; what it did not do is one.
    people.remove(&subject("leo")).expect("removed");
    assert_eq!(differences(&people, &right), []);
    settle(&mut people);
    assert_eq!(differences(&people, &right), [person("leo")]);
}

/// ACS-2.1: who is in no group reaches nothing, also as the provider says it.
#[test]
fn acs_2_1_an_invited_or_deactivated_person_carries_no_scope() {
    let (mut people, mut right) = whole();
    people
        .invite(invited("new", Assignment::Reader), at(2))
        .expect("an invitation");
    settle(&mut people);
    right.push(observed("new", None));
    assert_eq!(differences(&people, &right), []);
    right[3] = observed("new", Some(Assignment::Reader));
    assert_eq!(differences(&people, &right), [person("new")]);
    right[3] = observed("new", None);
    people.deactivate(&subject("leo")).expect("deactivated");
    settle(&mut people);
    assert_eq!(differences(&people, &right), [person("leo")]);
    right[1].is_deactivated = true;
    assert_eq!(differences(&people, &right), []);
}

fn group(name: &str, claims: &[(&str, &str)], clients: &[&str]) -> ObservedGroup {
    let claims = claims.iter();
    ObservedGroup {
        name: name.to_owned(),
        claims: claims
            .map(|(claim, value)| ((*claim).to_owned(), (*value).to_owned()))
            .collect(),
        clients: clients.iter().map(|client| (*client).to_owned()).collect(),
    }
}

/// The part of case 5m that the record sees.
#[test]
fn idp_4_8_case_5m_a_group_changed_by_hand_is_a_difference() {
    const ALL: [&str; 3] = ["ceyx", "manager", "ornis-console"];
    let clients = clients();
    let own = |role: Assignment| ObservedGroup {
        claims: clients.claims(role).into_iter().rev().collect(),
        ..group(&role.group(), &[], &ALL)
    };
    let right: Vec<_> = Assignment::ALL.into_iter().map(own).collect();
    assert_eq!(differing_groups(&right, &clients), []);
    let mut more = right.clone();
    more.push(group("finance", &[], &["other"]));
    assert_eq!(differing_groups(&more, &clients), []);
    more.push(group("outside", &[], &["ceyx"]));
    assert_eq!(
        differing_groups(&more, &clients),
        [Difference::Group("outside".to_owned())]
    );
    let reader = |changed: Option<ObservedGroup>| {
        let groups: Vec<_> = changed.into_iter().chain(right[1..].iter().cloned()).collect();
        differing_groups(&groups, &clients)
    };
    let expected = [Difference::Group("ornis-reader".to_owned())];
    let ceyx = ("ornis_scopes_ceyx", "accipiter:discover accipiter:query");
    assert_eq!(reader(Some(group("ornis-reader", &[ceyx], &ALL))), []);
    for wrong in [
        None,
        Some(group("ornis-reader", &[("ornis_scopes_ceyx", "accipiter:admin")], &ALL)),
        Some(group(
            "ornis-reader",
            &[ceyx, ("ornis_scopes_manager", "accipiter:admin")],
            &ALL,
        )),
        Some(group("ornis-reader", &[], &ALL)),
        Some(group("ornis-reader", &[ceyx], &["ceyx"])),
    ] {
        assert_eq!(reader(wrong.clone()), expected, "{wrong:?}");
    }
}

/// Cases 8 and 15.
#[test]
fn acs_2_3_acs_5_1_case_8_case_15_the_groups_of_a_company_give_the_roles() {
    let mapping = Mapping::new("ornis-admins".to_owned()).with(ProductRole::Reader, "7f3a-staff".to_owned());
    let roles = |groups: &[&str]| {
        let groups: Vec<String> = groups.iter().map(|group| (*group).to_owned()).collect();
        mapping.roles(Some(&groups))
    };
    assert_eq!(roles(&["finance-admin"]), []);
    assert_eq!(roles(&["7f3a-staff", "x"]), [ProductRole::Reader]);
    assert_eq!(roles(&["ornis-admins"]), [ProductRole::Administrator]);
    assert_eq!(roles(&["Ornis-Admins", "7f3a-staff "]), [], "byte for byte");
    assert_eq!(mapping.roles(None), [], "a token without the claim");
    assert_eq!(mapping.group(ProductRole::Author), None);
}

/// Case 14.
#[test]
fn acs_5_2_case_14_who_is_not_in_the_group_is_not_the_first_administrator() {
    let mapping = Mapping::new("ornis-admins".to_owned()).with(ProductRole::Reader, "staff".to_owned());
    for groups in [None, Some(vec![]), Some(vec!["staff".to_owned()])] {
        assert_eq!(
            mapping.admits_administrator(groups.as_deref()),
            Err(NotInGroup),
            "{groups:?}"
        );
    }
    assert_eq!(mapping.admits_administrator(Some(&["ornis-admins".to_owned()])), Ok(()));
    assert_eq!(NotInGroup.code(), Code::NotInGroup);
}

/// Case 12.
#[test]
fn acs_4_2_case_12_the_bound_is_the_lifetime_of_the_token() {
    assert_eq!(bound_in_minutes(at(0), at(3_600)), Some(60));
    assert_eq!(bound_in_minutes(at(0), at(301)), Some(6));
    assert_eq!(bound_in_minutes(at(0), at(1)), Some(1));
    assert_eq!(bound_in_minutes(at(5), at(5)), None);
    assert_eq!(bound_in_minutes(at(5), at(0)), None);
}

#[test]
fn acs_5_3_nobody_of_the_group_for_90_days_or_an_empty_group_is_severe() {
    let day = 24 * 60 * 60;
    let last = LastAdministrator {
        signed_in: at(0),
        is_empty: false,
    };
    assert!(!last.is_missing(at(89 * day)));
    assert!(last.is_missing(at(90 * day)));
    let empty = LastAdministrator { is_empty: true, ..last };
    assert!(empty.is_missing(at(1)));
}
