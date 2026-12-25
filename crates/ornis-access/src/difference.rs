//! The check of what the provider says of each person and each group against the record (ACS-1.10).

use crate::people::People;
use crate::person::{Person, Subject};
use crate::role::Assignment;
use std::collections::BTreeSet;

/// What the provider says of one person now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedPerson {
    /// Its subject.
    pub subject: Subject,
    /// Whether it cannot sign in.
    pub is_deactivated: bool,
    /// Whether it administers the provider (IDP-4.9).
    pub is_provider_administrator: bool,
    /// The names of its groups.
    pub groups: Vec<String>,
    /// What its access token would carry, once it was read; `None` when no client would give it one.
    pub scopes: Option<ObservedScopes>,
}

/// The claim [`SCOPES_CLAIM`](crate::SCOPES_CLAIM) of the token that a person would receive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObservedScopes {
    /// The token has no such claim.
    Absent,
    /// It is one text.
    Text(String),
    /// It is anything else, such as the list that two groups give.
    Other,
}

/// What the provider says of one group now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedGroup {
    /// Its name.
    pub name: String,
    /// Its claims, each with its value.
    pub claims: Vec<(String, String)>,
    /// The clients that it may use.
    pub clients: BTreeSet<String>,
}

/// Who or what differs from the record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    /// This person, by its name when `ornis` has it.
    Person(Subject, Option<String>),
    /// The group of this name.
    Group(String),
}

/// Whether what the provider says of a person is exactly what the record of `person` asks.
pub fn agrees(person: &Person, observed: &ObservedPerson) -> bool {
    if observed.is_provider_administrator || observed.is_deactivated != person.is_deactivated {
        return false;
    }
    if person.is_deactivated {
        // The provider refuses it: what its token would carry reaches nobody.
        return true;
    }
    let group = person.group();
    let own: Vec<Assignment> = observed
        .groups
        .iter()
        .filter_map(|name| Assignment::of_group(name))
        .collect();
    let scopes = match (group, &observed.scopes) {
        (None, scopes) => matches!(scopes, None | Some(ObservedScopes::Absent)),
        (Some(group), Some(ObservedScopes::Text(scopes))) => *scopes == group.scopes_claim(),
        (Some(_), _) => false,
    };
    own == group.into_iter().collect::<Vec<_>>() && scopes
}

/// Everybody whom the provider and the record see differently. `ignored` are the accounts of the
/// provider that are no persons (IDP-4.10). A person whom the provider still has to be told something of is
/// left out: the difference is known.
pub fn differing_people(people: &People, observed: &[ObservedPerson], ignored: &[Subject]) -> Vec<Difference> {
    let mut differences = Vec::new();
    for person in people.present().filter(|person| person.pending.is_none()) {
        let found = observed.iter().find(|observed| observed.subject == person.subject);
        if !found.is_some_and(|observed| agrees(person, observed)) {
            differences.push(Difference::Person(person.subject.clone(), Some(person.name.clone())));
        }
    }
    let is_strange = |observed: &&ObservedPerson| {
        let known = people.person(&observed.subject);
        !ignored.contains(&observed.subject) && known.is_none_or(|person| person.is_removed && person.pending.is_none())
    };
    let strangers = observed.iter().filter(is_strange);
    let name = |subject: &Subject| people.person(subject).map(|person| person.name.clone());
    differences.extend(strangers.map(|one| Difference::Person(one.subject.clone(), name(&one.subject))));
    differences
}

/// Every group that is not as the preparation left it: one of `ornis` without its exact claim or its exact
/// clients, and any other that may use a client of the installation (IDP-4.8, IDP-7.4).
pub fn differing_groups(observed: &[ObservedGroup], clients: &BTreeSet<String>) -> Vec<Difference> {
    let mut differences = Vec::new();
    for assignment in Assignment::ALL {
        let name = assignment.group();
        let claim = vec![(crate::SCOPES_CLAIM.to_owned(), assignment.scopes_claim())];
        let mut same = observed.iter().filter(|group| group.name == name);
        let is_right = |group: &ObservedGroup| group.claims == claim && group.clients == *clients;
        if !(same.next().is_some_and(is_right) && same.next().is_none()) {
            differences.push(Difference::Group(name));
        }
    }
    let others = observed
        .iter()
        .filter(|group| Assignment::of_group(&group.name).is_none());
    let entering = others.filter(|group| !group.clients.is_disjoint(clients));
    differences.extend(entering.map(|group| Difference::Group(group.name.clone())));
    differences
}
