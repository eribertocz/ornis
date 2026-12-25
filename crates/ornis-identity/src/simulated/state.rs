//! What the provider in memory holds.

use super::ProviderFault;
use crate::door::{Answered, Event, ProviderError};
use crate::plan::Plan;
use ornis_access::{ObservedGroup, ObservedPasskey, ObservedScopes, SCOPES_CLAIM, Subject};
use std::collections::{BTreeMap, BTreeSet};
use std::time::SystemTime;

#[derive(Clone, Default)]
pub(super) struct Someone {
    pub user_name: String,
    pub is_deactivated: bool,
    pub is_administrator: bool,
    /// The claim of scopes that somebody wrote on it.
    pub claim: Option<String>,
    pub groups: BTreeSet<String>,
    pub passkeys: Vec<ObservedPasskey>,
    pub sessions: Vec<String>,
    pub refresh_tokens: usize,
}

pub(super) struct Code {
    pub text: String,
    pub subject: Subject,
    pub ends: SystemTime,
}

#[derive(Default)]
pub(super) struct State {
    pub people: BTreeMap<Subject, Someone>,
    pub groups: BTreeMap<String, ObservedGroup>,
    pub clients: BTreeSet<String>,
    pub codes: Vec<Code>,
    pub events: Vec<Event>,
    /// The scopes of a person after each change, `None` while no client gives it a token.
    pub history: Vec<(Subject, Option<String>)>,
    /// The persons whose modules were told that every session ended.
    pub told: Vec<Subject>,
    pub calls: usize,
    pub fault: Option<(usize, ProviderFault)>,
    pub made: usize,
    pub plan: Option<Plan>,
}

impl State {
    /// The next text that no other has.
    pub fn new_text(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("{kind}-{:06}", self.made)
    }

    pub fn someone(&mut self, subject: &Subject) -> Answered<&mut Someone> {
        self.people.get_mut(subject).ok_or(ProviderError::Missing)
    }

    /// The scopes that the token of `subject` would carry now.
    pub fn scopes(&self, subject: &Subject) -> Option<ObservedScopes> {
        let person = self.people.get(subject)?;
        let claims: BTreeSet<&str> = person
            .groups
            .iter()
            .filter_map(|name| self.groups.get(name))
            .flat_map(|group| &group.claims)
            .filter(|(name, _)| name == SCOPES_CLAIM)
            .map(|(_, value)| value.as_str())
            .collect();
        // One of the person hides those of its groups.
        let claims = person.claim.as_deref().map_or(claims, |own| BTreeSet::from([own]));
        let enters = person
            .groups
            .iter()
            .any(|name| self.groups.get(name).is_some_and(|group| !group.clients.is_empty()));
        let scopes = match claims.iter().collect::<Vec<_>>().as_slice() {
            [] => ObservedScopes::Absent,
            [one] => ObservedScopes::Text((**one).to_owned()),
            _ => ObservedScopes::Other,
        };
        enters.then_some(scopes)
    }

    /// Keep what `subject` may do from now on.
    pub fn note(&mut self, subject: &Subject) {
        let is_active = self.people.get(subject).is_some_and(|person| !person.is_deactivated);
        let scopes = match self.scopes(subject) {
            Some(ObservedScopes::Text(scopes)) if is_active => Some(scopes),
            Some(ObservedScopes::Other) if is_active => Some("several".to_owned()),
            _ => None,
        };
        self.history.push((subject.clone(), scopes));
    }
}
