//! The check of what the provider says of each person and each group against the record (ACS-1.10).

use crate::clients::Clients;
use crate::people::People;
use crate::person::{Person, Subject};
use crate::role::Assignment;
use std::collections::{BTreeMap, BTreeSet};

/// What the provider says of one person now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedPerson {
    /// Its subject.
    pub subject: Subject,
    /// Whether it cannot sign in.
    pub is_deactivated: bool,
    /// Whether it administers the provider (IDP-4.9).
    pub is_provider_administrator: bool,
    /// Whether somebody wrote a claim of scopes on it, which hides that of its group.
    pub has_own_scopes: bool,
    /// The names of its groups.
    pub groups: Vec<String>,
    /// What its access token would carry in each client, by its identifier; `None` when that client would give it none.
    pub scopes: BTreeMap<String, Option<ObservedScopes>>,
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

/// Whether every token of `observed` has exactly the scopes of `group` that its client asks for (ACS-1.11).
fn has_right_scopes(clients: &Clients, group: Option<Assignment>, observed: &ObservedPerson) -> bool {
    let is_right = |client: &String| {
        let expected = group.and_then(|group| clients.scopes(client, group));
        match (expected, observed.scopes.get(client)) {
            (Some(expected), Some(Some(ObservedScopes::Text(scopes)))) => *scopes == expected,
            (None, Some(Some(ObservedScopes::Absent))) => true,
            // Without a group no client gives it a token.
            (None, Some(None)) => group.is_none(),
            _ => false,
        }
    };
    clients.identifiers().iter().all(is_right)
}

/// Whether what the provider says of a person is exactly what the record of `person` asks, with the clients `clients`.
pub fn agrees(person: &Person, observed: &ObservedPerson, clients: &Clients) -> bool {
    let has_more = observed.is_provider_administrator || observed.has_own_scopes;
    if has_more || observed.is_deactivated != person.is_deactivated {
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
    own == group.into_iter().collect::<Vec<_>>() && has_right_scopes(clients, group, observed)
}

/// Whether a person of whom the provider says `observed` may enter a group of `ornis`: without the mark of administrator, and
/// with no claim but those of its group. Otherwise it would have more than its role (ACS-1.10, IDP-4.9).
pub fn may_enter(observed: &ObservedPerson, clients: &Clients) -> bool {
    let own: Vec<Assignment> = observed
        .groups
        .iter()
        .filter_map(|name| Assignment::of_group(name))
        .collect();
    let has_right_claim = match own.as_slice() {
        [] => has_right_scopes(clients, None, observed),
        [group] => has_right_scopes(clients, Some(*group), observed),
        // Two groups give no claim that says something: both are replaced.
        _ => true,
    };
    !observed.is_provider_administrator && !observed.has_own_scopes && has_right_claim
}

/// Everybody whom the provider and the record see differently. `ignored` are the accounts of the
/// provider that are no persons (IDP-4.10). A person whom the provider still has to be told something of is
/// left out, unless it was told and still differs.
pub fn differing_people(
    people: &People,
    (observed, clients): (&[ObservedPerson], &Clients),
    ignored: &[Subject],
) -> Vec<Difference> {
    let mut differences = Vec::new();
    let is_looked_at = |person: &&Person| person.pending.is_none() || person.differs;
    for person in people.present().filter(is_looked_at) {
        let found = observed.iter().find(|observed| observed.subject == person.subject);
        let differs = person.pending.is_some() || !found.is_some_and(|observed| agrees(person, observed, clients));
        if differs {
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

/// Every group that is not as the preparation left it: one of `ornis` without its exact claims or its exact
/// clients, and any other that may use a client of the installation (IDP-4.8, IDP-7.4).
pub fn differing_groups(observed: &[ObservedGroup], clients: &Clients) -> Vec<Difference> {
    let (mut differences, identifiers) = (Vec::new(), clients.identifiers());
    for assignment in Assignment::ALL {
        let name = assignment.group();
        let expected = clients.claims(assignment);
        let has_its_claims = |group: &ObservedGroup| {
            group.claims.len() == expected.len() && expected.iter().all(|claim| group.claims.contains(claim))
        };
        let mut same = observed.iter().filter(|group| group.name == name);
        let is_right = |group: &ObservedGroup| has_its_claims(group) && group.clients == identifiers;
        if !(same.next().is_some_and(is_right) && same.next().is_none()) {
            differences.push(Difference::Group(name));
        }
    }
    let others = observed
        .iter()
        .filter(|group| Assignment::of_group(&group.name).is_none());
    let entering = others.filter(|group| !group.clients.is_disjoint(&identifiers));
    differences.extend(entering.map(|group| Difference::Group(group.name.clone())));
    differences
}
