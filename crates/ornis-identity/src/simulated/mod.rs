//! A bundled provider in memory, for the tests: it answers as Pocket ID does, and fails at a chosen call
//! (ARC-4.4). Its copies are the same provider.

mod answers;
mod state;

use self::state::{Someone, State};
use crate::door::{Answered, Event, EventKind, ProviderError, Voided};
use crate::plan::Plan;
use crate::secret::Secret;
use ornis_access::{ObservedGroup, ObservedPasskey, Subject};
use ornis_clock::Clock;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// What a simulated provider does at a chosen call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderFault {
    /// It does not answer, and did nothing.
    Before,
    /// It does what was asked, and its answer never comes.
    After,
    /// It does nothing at this call nor at any later one, as after a power cut.
    Dead,
}

/// The bundled provider of a test.
#[derive(Clone)]
pub struct SimulatedProvider {
    state: Arc<Mutex<State>>,
    clock: Arc<dyn Clock + Send + Sync>,
}

/// The state of a simulated provider at one moment.
#[derive(Clone)]
pub struct ProviderCopy(State);

impl SimulatedProvider {
    /// A provider with nobody, whose time is that of `clock`.
    pub fn new(clock: Arc<dyn Clock + Send + Sync>) -> Self {
        Self {
            state: Arc::default(),
            clock,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Everything that its folder has now, as its export writes it.
    pub fn exported(&self) -> ProviderCopy {
        ProviderCopy(self.state().clone())
    }

    /// Have what `copy` has, as after its import. What it was asked and which call fails are not of its folder.
    pub fn import(&self, copy: &ProviderCopy) {
        let mut state = self.state();
        let (calls, fault, made) = (state.calls, state.fault, state.made);
        *state = copy.0.clone();
        (state.calls, state.fault, state.made) = (calls, fault, made);
    }

    /// Meet `fault` at the call number `call` from now, the first being 1.
    pub fn fail_at(&self, call: usize, fault: ProviderFault) {
        let mut state = self.state();
        (state.calls, state.fault) = (0, Some((call, fault)));
    }

    /// Work again.
    pub fn repair(&self) {
        self.state().fault = None;
    }

    /// How many calls were made since the last [`SimulatedProvider::fail_at`].
    pub fn calls(&self) -> usize {
        self.state().calls
    }

    /// One call: `change` happens or not, and is answered or not, as the fault says.
    fn call<T>(&self, change: impl FnOnce(&mut State, SystemTime) -> Answered<T>) -> Answered<T> {
        let mut state = self.state();
        state.calls += 1;
        let (calls, now) = (state.calls, self.clock.now());
        match state.fault {
            Some((at, ProviderFault::Before)) if at == calls => Err(ProviderError::Unreachable),
            Some((at, ProviderFault::Dead)) if at <= calls => Err(ProviderError::Unreachable),
            Some((at, ProviderFault::After)) if at == calls => {
                let _lost = change(&mut state, now);
                Err(ProviderError::Unreachable)
            }
            _ => change(&mut state, now),
        }
    }

    /// Use `code` as a person with a browser does; whether it opened a session.
    pub fn use_code(&self, code: &Secret) -> bool {
        self.open_with(&mut self.state(), code) == Voided::Done
    }

    fn open_with(&self, state: &mut State, code: &Secret) -> Voided {
        let now = self.clock.now();
        let found = state.codes.iter().position(|known| known.text == code.expose());
        let Some(position) = found.filter(|position| state.codes[*position].ends > now) else {
            return Voided::NotTaken;
        };
        let subject = state.codes[position].subject.clone();
        let session = state.new_text("session");
        let Some(person) = state.people.get_mut(&subject) else {
            return Voided::NotTaken;
        };
        if person.is_deactivated {
            return Voided::Deactivated;
        }
        person.sessions.push(session);
        person.refresh_tokens += 1;
        state.codes.remove(position);
        Voided::Done
    }

    /// Make a passkey of `subject`, as whoever has an open session of it can; its identifier.
    pub fn add_passkey(&self, subject: &Subject) -> Option<String> {
        let now = self.clock.now();
        let mut state = self.state();
        let (identifier, event) = (state.new_text("passkey"), state.new_text("event"));
        let person = state
            .people
            .get_mut(subject)
            .filter(|person| !person.sessions.is_empty())?;
        person.passkeys.push(ObservedPasskey {
            identifier: identifier.clone(),
            created: now,
        });
        state.events.push(Event {
            identifier: event,
            kind: EventKind::PasskeyAdded,
            subject: subject.clone(),
            instant: now,
        });
        Some(identifier)
    }

    /// Sign `subject` in with a passkey; whether it entered.
    pub fn sign_in(&self, subject: &Subject, passkey: &str) -> bool {
        let now = self.clock.now();
        let mut state = self.state();
        let (session, event) = (state.new_text("session"), state.new_text("event"));
        let has = |person: &&mut Someone| {
            !person.is_deactivated && person.passkeys.iter().any(|known| known.identifier == passkey)
        };
        let Some(person) = state.people.get_mut(subject).filter(has) else {
            return false;
        };
        person.sessions.push(session);
        person.refresh_tokens += 1;
        state.events.push(Event {
            identifier: event,
            kind: EventKind::SignedIn,
            subject: subject.clone(),
            instant: now,
        });
        true
    }

    /// How many sessions `subject` has open, and how many refresh tokens would give it new tokens.
    pub fn open(&self, subject: &Subject) -> (usize, usize) {
        let state = self.state();
        let person = state.people.get(subject);
        person.map_or((0, 0), |person| {
            let renews = !person.is_deactivated && !person.groups.is_empty();
            (person.sessions.len(), if renews { person.refresh_tokens } else { 0 })
        })
    }

    /// What `subject` could do after each change, in order.
    pub fn history(&self, subject: &Subject) -> Vec<Option<String>> {
        let state = self.state();
        let own = state.history.iter().filter(|(known, _)| known == subject);
        own.map(|(_, scopes)| scopes.clone()).collect()
    }

    /// How often the modules were told that every session of `subject` ended.
    pub fn told(&self, subject: &Subject) -> usize {
        self.state().told.iter().filter(|known| *known == subject).count()
    }

    /// Change a person outside `ornis`: add it to `group`, and give or take the mark of administrator of
    /// the provider.
    pub fn change_outside(&self, subject: &Subject, group: Option<&str>, is_administrator: bool) {
        if let Ok(person) = self.state().someone(subject) {
            person.groups.extend(group.map(str::to_owned));
            person.is_administrator = is_administrator;
        }
    }

    /// Write a claim of scopes on a person outside `ornis`, or take it away.
    pub fn claim_outside(&self, subject: &Subject, claim: Option<String>) {
        if let Ok(person) = self.state().someone(subject) {
            person.claim = claim;
        }
    }

    /// Change a group outside `ornis`.
    pub fn put_group(&self, group: ObservedGroup) {
        self.state().groups.insert(group.name.clone(), group);
    }

    /// The secrets that `client` has, from the earliest to the latest.
    pub fn secrets(&self, client: &str) -> Vec<String> {
        self.state().secrets.get(client).cloned().unwrap_or_default()
    }

    /// What the last preparation wrote.
    pub fn plan(&self) -> Option<Plan> {
        self.state().plan.clone()
    }
}
