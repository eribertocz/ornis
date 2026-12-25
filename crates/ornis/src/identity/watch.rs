//! What time changes of the people: links and codes that end, passkeys that nobody expected, what the provider
//! was not told yet, and the check of the provider against the record.

use crate::identity::service::{PeopleError, PeopleService};
use crate::identity::telling::{NotTold, observe};
use crate::network::Change;
use ornis_access::{Asked, Difference, ObservedPerson, People, Subject, differing_groups, differing_people};
use ornis_clock::{Lifetime, Monotonic};
use ornis_identity::{EventKind, ProviderError, Voided};
use ornis_notices::{Cause, Person as Told};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How often the provider is compared with the record (ACS-1.10).
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long the check waits between two persons, so that whoever signs in meanwhile does not wait: the provider
/// lets each address make 100 calls in a second.
const CHECK_PAUSE: Duration = Duration::from_millis(40);
/// How far back the log is read again: its instants are of the second, and an entry may be written late.
const OVERLAP: Duration = Duration::from_secs(5);

/// The watch of the people between two looks.
pub struct PeopleWatch {
    service: Arc<PeopleService>,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// The clients that the groups of `ornis` may use, as the preparation left them.
    clients: BTreeSet<String>,
    /// Until when the log was read; `None` until every passkey was looked at once.
    read_until: Option<SystemTime>,
    next_check: Option<Lifetime>,
    has_started: bool,
    check_pause: Duration,
}

impl PeopleWatch {
    /// A watch of `service`, whose clients are `clients`.
    pub fn new(
        service: Arc<PeopleService>,
        monotonic: Arc<dyn Monotonic + Send + Sync>,
        clients: BTreeSet<String>,
    ) -> Self {
        Self {
            service,
            monotonic,
            clients,
            read_until: None,
            next_check: None,
            has_started: false,
            check_pause: CHECK_PAUSE,
        }
    }

    /// The same, that does not wait in its check: for tests.
    #[must_use]
    pub const fn without_pause(mut self) -> Self {
        self.check_pause = Duration::ZERO;
        self
    }

    /// Look once: the notices that change. What fails now is done at the next look, and when the provider
    /// does not answer nothing is supposed of it.
    pub fn look(&mut self) -> Vec<Change> {
        let mut changes = Vec::new();
        // The time ends links and codes also while the provider is silent.
        let _links = self.end_links();
        let _codes = self.end_codes();
        if let Ok(found) = self.look_at_passkeys() {
            changes.extend(found);
        }
        let _told = self.tell_everybody();
        let is_due = self
            .next_check
            .is_none_or(|next| next.remaining(self.monotonic.as_ref()).is_none());
        if is_due && let Ok(found) = self.check() {
            changes.extend(found);
            self.next_check = Some(Lifetime::starting_now(self.monotonic.as_ref(), CHECK_EVERY));
        }
        changes.extend(asked(&self.service.people(), self.service.shared.clock.now()));
        changes
    }

    /// Ask for the check of everybody at the next look, as after each start.
    pub fn check_soon(&mut self) {
        self.next_check = None;
    }

    /// End the links whose time ended, and the registrations without a link that lives. The passkeys are looked
    /// at first: one that was made in time, while `ornis` was stopped, is of its registration.
    fn end_links(&self) -> Result<(), PeopleError> {
        let _turn = self.service.turn();
        self.service.links().look()?;
        let now = self.service.shared.clock.now();
        let people = self.service.people();
        for person in people.present() {
            let is_open = person
                .admission
                .as_ref()
                .is_some_and(|admission| now <= admission.until);
            let has_link = self.service.links().of(person.subject.as_str()).is_some();
            if person.admission.is_some() && !is_open && !has_link {
                self.service.look_at(&person.subject)?;
                self.service.close_registration(&person.subject)?;
            }
        }
        Ok(())
    }

    /// Void each code 30 seconds before its end, every code at the first look, and one that ended by itself
    /// as soon as the clock went back (IDP-8.5); then end what the codes opened whose time ended.
    fn end_codes(&mut self) -> Result<(), PeopleError> {
        let _turn = self.service.turn();
        let service = &self.service;
        let codes = service.codes().all();
        let now = service.shared.clock.now();
        let mut left = Ok(());
        for code in codes {
            let went_back = service.codes().has_ended(&code) && now < code.expires;
            if !self.has_started || went_back || code.is_due(now) {
                match service.shared.void(&code) {
                    Ok(Voided::Done | Voided::NotTaken | Voided::Deactivated) => {}
                    Err(error) => left = Err(error),
                }
            }
        }
        service.codes().note_ended(now);
        self.has_started |= left.is_ok();
        service.shared.file.change(|people| people.end_codes(now))?;
        left.map_err(super::registration::told_error)
    }

    /// Look at the passkeys of everybody at the first look, and then of whoever the log names (IDP-4.11).
    fn look_at_passkeys(&mut self) -> Result<Vec<Change>, PeopleError> {
        let _turn = self.service.turn();
        let service = &self.service;
        let now = service.shared.clock.now();
        let subjects: BTreeSet<Subject> = match self.read_until {
            None => service
                .people()
                .present()
                .map(|person| person.subject.clone())
                .collect(),
            Some(since) => {
                let events = service.shared.provider.events(EventKind::PasskeyAdded, since)?;
                events.into_iter().map(|event| event.subject).collect()
            }
        };
        let mut changes = Vec::new();
        for subject in subjects {
            // One that is of nobody is found by the check.
            let Some(person) = service.people().person(&subject).cloned() else {
                continue;
            };
            let seen = match service.look_at(&subject) {
                Err(PeopleError::Provider(ProviderError::Missing)) => continue,
                seen => seen?,
            };
            if seen.unknown > 0 {
                let person = told(&service.people(), &subject, &person.name);
                changes.push(Change::Happened(Cause::PasskeyRemoved {
                    person: person.0,
                    name: person.1,
                }));
            }
        }
        let since = self.read_until.unwrap_or(now);
        let signed = service.shared.provider.events(EventKind::SignedIn, since)?;
        service.shared.file.change(|people| {
            for event in &signed {
                people.signed_in(&event.subject, event.instant);
            }
        })?;
        self.read_until = Some(now.checked_sub(OVERLAP).unwrap_or(now));
        Ok(changes)
    }

    /// Tell the provider what it was not told, person by person, until it does not answer.
    fn tell_everybody(&self) -> Result<(), PeopleError> {
        let owed: Vec<Subject> = {
            let people = self.service.people();
            people.unsettled().map(|person| person.subject.clone()).collect()
        };
        for subject in owed {
            let _turn = self.service.turn();
            match self.service.shared.tell(&subject) {
                Err(NotTold::Provider(ProviderError::Unreachable)) => {
                    return Err(ProviderError::Unreachable.into());
                }
                Err(NotTold::Disk(error)) => return Err(error.into()),
                // One person that the provider refuses does not stop the others: the check tells it.
                Ok(()) | Err(NotTold::Provider(_) | NotTold::Differs) => {}
            }
        }
        Ok(())
    }

    /// Compare everybody and every group with the record (ACS-1.10, IDP-4.8, IDP-4.9). Nothing is changed.
    fn check(&self) -> Result<Vec<Change>, PeopleError> {
        let provider = self.service.shared.provider.as_ref();
        if !provider.is_closed()? {
            return Err(ProviderError::Unintelligible.into());
        }
        let mut observed: Vec<ObservedPerson> = Vec::new();
        for account in provider.accounts()? {
            let subject = account.subject.clone();
            observed.extend(observe(provider, subject, Some(account))?);
            std::thread::sleep(self.check_pause);
        }
        let groups = provider.groups()?;
        // What the people are is read after what the provider said: a change between both is no difference.
        let _turn = self.service.turn();
        let people = self.service.people();
        let mut differences = differing_people(&people, &observed, &[]);
        differences.retain(|difference| match difference {
            Difference::Person(subject, _) => self.differs_still(&people, subject),
            Difference::Group(_) => true,
        });
        differences.extend(differing_groups(&groups, &self.clients));
        let causes: Vec<Cause> = differences
            .iter()
            .map(|difference| cause_of(&people, difference))
            .collect();
        Ok(vec![Change::OnlyRolesOf(causes)])
    }

    /// Look at one person again, because it may have changed while the others were read.
    fn differs_still(&self, people: &People, subject: &Subject) -> bool {
        let provider = self.service.shared.provider.as_ref();
        match observe(provider, subject.clone(), None) {
            Ok(observed) => {
                let seen: Vec<ObservedPerson> = observed.into_iter().collect();
                let differences = differing_people(people, &seen, &[]);
                differences
                    .iter()
                    .any(|difference| matches!(difference, Difference::Person(found, _) if found == subject))
            }
            // It was seen different once, and nobody can say now that it is not.
            Err(_) => true,
        }
    }
}

/// The person `subject` as a notice names it.
fn told(people: &People, subject: &Subject, name: &str) -> (Told, String) {
    let person = Told {
        issuer: people.issuer().to_owned(),
        subject: subject.to_string(),
    };
    (person, name.to_owned())
}

fn cause_of(people: &People, difference: &Difference) -> Cause {
    let (person, name) = match difference {
        Difference::Person(subject, name) => told(people, subject, name.as_deref().unwrap_or(subject.as_str())),
        // A group is named as it is in the provider.
        Difference::Group(name) => {
            let person = Told {
                issuer: people.issuer().to_owned(),
                subject: name.clone(),
            };
            (person, name.clone())
        }
    };
    Cause::RolesDiffer { person, name }
}

/// The notices that the people ask for now, and those that are solved, also of who was removed.
fn asked(people: &People, now: SystemTime) -> Vec<Change> {
    let asked = people.asked(now);
    let change = |is_asked: bool, cause: Cause| {
        if is_asked {
            Change::Found(cause)
        } else {
            Change::Solved(cause)
        }
    };
    let count = people.active_administrators();
    let mut changes = vec![
        change(asked.contains(&Asked::NoAdministrator), Cause::NoAdministrator),
        change(asked.contains(&Asked::SecondAdministrator), Cause::SecondAdministrator),
        change(
            asked.contains(&Asked::ManyAdministrators(count)),
            Cause::ManyAdministrators { count },
        ),
        change(asked.contains(&Asked::Review), Cause::ReviewAdministrators),
    ];
    for person in people.everybody() {
        let of = |ask: fn(Subject) -> Asked| asked.contains(&ask(person.subject.clone()));
        let (told, name) = told(people, &person.subject, &person.name);
        let (absent, waits) = (told.clone(), told.clone());
        changes.extend([
            change(of(Asked::SecondPasskey), Cause::SecondPasskey { person: told }),
            change(
                of(Asked::AbsentAdministrator),
                Cause::AdministratorAbsent {
                    person: absent,
                    name: name.clone(),
                },
            ),
            change(
                of(Asked::WaitingAdministrator),
                Cause::AdministratorWaits { person: waits, name },
            ),
        ]);
    }
    changes
}
