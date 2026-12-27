//! The two interfaces of the door, on the provider in memory.

use super::SimulatedProvider;
use super::state::{Code, Someone};
use crate::door::{
    Account, Answered, Event, EventKind, IdentityProvider, NewAccount, Preparation, ProviderError, Voided, WhichSecret,
};
use crate::plan::{ADMINISTRATION_CLIENT, Plan, SETUP_PERSON};
use crate::secret::Secret;
use ornis_access::{Assignment, ObservedGroup, ObservedPasskey, ObservedScopes, Subject};
use std::time::{Duration, SystemTime};

impl IdentityProvider for SimulatedProvider {
    fn is_closed(&self) -> Answered<bool> {
        let is_setup = |person: &Someone| person.user_name == SETUP_PERSON && person.is_deactivated;
        self.call(|state, _| Ok(state.people.values().any(is_setup)))
    }

    fn accounts(&self) -> Answered<Vec<Account>> {
        self.call(|state, _| {
            let people = state
                .people
                .iter()
                .filter(|(_, person)| person.user_name != SETUP_PERSON);
            Ok(people.map(|(subject, person)| account(subject, person)).collect())
        })
    }

    fn account(&self, subject: &Subject) -> Answered<Option<Account>> {
        self.call(|state, _| Ok(state.people.get(subject).map(|person| account(subject, person))))
    }

    fn create(&self, new: &NewAccount) -> Answered<()> {
        self.call(|state, _| {
            let same =
                |(subject, person): (&Subject, &Someone)| (*subject == new.subject, person.user_name == new.user_name);
            match state.people.iter().map(same).find(|same| same.0 || same.1) {
                Some((true, true)) => Ok(()),
                Some(_) => Err(ProviderError::Refused(409)),
                None => {
                    let person = Someone {
                        user_name: new.user_name.clone(),
                        ..Someone::default()
                    };
                    state.people.insert(new.subject.clone(), person);
                    Ok(())
                }
            }
        })
    }

    fn remove(&self, subject: &Subject) -> Answered<()> {
        self.call(|state, _| {
            if state.people.remove(subject).is_some() {
                state.told.push(subject.clone());
                state.note(subject);
            }
            Ok(())
        })
    }

    fn set_active(&self, subject: &Subject, is_active: bool) -> Answered<()> {
        self.call(|state, _| {
            let person = state.someone(subject)?;
            person.is_deactivated = !is_active;
            if !is_active {
                // As the program does when it is cut: a refresh token of before may stay (ACS-4.1, 3).
                person.sessions.clear();
                state.told.push(subject.clone());
            }
            state.note(subject);
            Ok(())
        })
    }

    fn set_groups(&self, subject: &Subject, groups: &[String]) -> Answered<()> {
        self.call(|state, _| {
            if groups.iter().any(|name| !state.groups.contains_key(name)) {
                return Err(ProviderError::Missing);
            }
            let person = state.someone(subject)?;
            person.groups = groups.iter().cloned().collect();
            if groups.is_empty() {
                state.told.push(subject.clone());
            }
            state.note(subject);
            Ok(())
        })
    }

    fn end_sessions(&self, subject: &Subject) -> Answered<()> {
        self.call(|state, _| {
            if let Some(person) = state.people.get_mut(subject) {
                person.sessions.clear();
                person.refresh_tokens = 0;
            }
            Ok(())
        })
    }

    fn end_session(&self, subject: &Subject, session: &str) -> Answered<()> {
        self.call(|state, _| {
            state.someone(subject)?.sessions.retain(|known| known != session);
            Ok(())
        })
    }

    fn passkeys(&self, subject: &Subject) -> Answered<Vec<ObservedPasskey>> {
        self.call(|state, _| Ok(state.someone(subject)?.passkeys.clone()))
    }

    fn remove_passkey(&self, subject: &Subject, passkey: &str) -> Answered<()> {
        self.call(|state, _| {
            let person = state.someone(subject)?;
            person.passkeys.retain(|known| known.identifier != passkey);
            Ok(())
        })
    }

    fn login_code(&self, subject: &Subject, lifetime: Duration) -> Answered<Secret> {
        self.call(|state, now| {
            state.someone(subject)?;
            let text = state.new_text("code");
            state.codes.push(Code {
                text: text.clone(),
                subject: subject.clone(),
                ends: now + lifetime,
            });
            Ok(Secret::new(text))
        })
    }

    fn void_code(&self, code: &Secret) -> Answered<Voided> {
        self.call(|state, _| {
            let voided = self.open_with(state, code);
            if voided == Voided::Done {
                // The session that this opened is the last one made.
                let last = format!("session-{:06}", state.made);
                for person in state
                    .people
                    .values_mut()
                    .filter(|person| person.sessions.contains(&last))
                {
                    person.sessions.retain(|session| *session != last);
                    person.refresh_tokens = person.refresh_tokens.saturating_sub(1);
                }
            }
            Ok(voided)
        })
    }

    fn scopes(&self, subject: &Subject, client: &str) -> Answered<Option<ObservedScopes>> {
        self.call(|state, _| {
            state.someone(subject)?;
            Ok(state.scopes(subject, client))
        })
    }

    fn groups(&self) -> Answered<Vec<ObservedGroup>> {
        self.call(|state, _| Ok(state.groups.values().cloned().collect()))
    }

    fn events(&self, kind: EventKind, since: SystemTime) -> Answered<Vec<Event>> {
        self.call(|state, _| {
            let events = state.events.iter().rev();
            let wanted = events.filter(|event| event.kind == kind && event.instant >= since);
            Ok(wanted.cloned().collect())
        })
    }
}

fn account(subject: &Subject, person: &Someone) -> Account {
    Account {
        subject: subject.clone(),
        user_name: person.user_name.clone(),
        is_deactivated: person.is_deactivated,
        is_provider_administrator: person.is_administrator,
        has_own_scopes: person.claim.is_some(),
        groups: person.groups.iter().cloned().collect(),
    }
}

impl Preparation for SimulatedProvider {
    fn close(&self) -> Answered<()> {
        let setup = Subject::try_from(SETUP_PERSON.to_owned()).map_err(|_| ProviderError::Unintelligible)?;
        self.call(|state, _| {
            let person = Someone {
                user_name: SETUP_PERSON.to_owned(),
                is_deactivated: true,
                ..Someone::default()
            };
            state.people.insert(setup, person);
            Ok(())
        })
    }

    fn add_secret(&self, client: &str, secret: &Secret) -> Answered<()> {
        self.call(|state, _| {
            let known = state.secrets.get_mut(client).ok_or(ProviderError::Missing)?;
            known.drain(..known.len().saturating_sub(1));
            known.push(secret.expose().to_owned());
            Ok(())
        })
    }

    fn keep_secret(&self, client: &str, kept: WhichSecret) -> Answered<()> {
        self.call(|state, _| {
            let known = state.secrets.get_mut(client).ok_or(ProviderError::Missing)?;
            match kept {
                WhichSecret::Earliest => known.truncate(1),
                WhichSecret::Latest => drop(known.drain(..known.len().saturating_sub(1))),
            }
            Ok(())
        })
    }

    fn takes_secret(&self, client: &str, secret: &Secret) -> Answered<bool> {
        self.call(|state, _| Ok(state.takes(client, secret)))
    }

    fn prepare(&self, plan: &Plan) -> Answered<()> {
        self.close()?;
        for assignment in Assignment::ALL {
            self.call(|state, _| {
                let group = ObservedGroup {
                    name: assignment.group(),
                    claims: plan.asked().claims(assignment),
                    clients: state.clients.clone(),
                };
                state.groups.insert(group.name.clone(), group);
                Ok(())
            })?;
        }
        for client in &plan.clients {
            self.call(|state, _| {
                state.clients.insert(client.identifier.clone());
                for assignment in Assignment::ALL {
                    if let Some(group) = state.groups.get_mut(&assignment.group()) {
                        group.clients.insert(client.identifier.clone());
                    }
                }
                Ok(())
            })?;
        }
        self.call(|state, _| {
            debug_assert!(
                !state.clients.contains(ADMINISTRATION_CLIENT),
                "it is no client of a person"
            );
            let of_clients = plan
                .clients
                .iter()
                .map(|client| (client.identifier.as_str(), client.secret.as_ref()));
            for (client, secret) in of_clients.chain([(ADMINISTRATION_CLIENT, Some(&plan.administration_secret))]) {
                let secrets = secret.iter().map(|secret| secret.expose().to_owned()).collect();
                state.secrets.insert(client.to_owned(), secrets);
            }
            state.plan = Some(plan.clone());
            Ok(())
        })
    }
}
