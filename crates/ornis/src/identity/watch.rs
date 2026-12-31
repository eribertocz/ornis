//! What time changes of the people: links and codes that end, passkeys that nobody expected, what the provider
//! was not told yet, and the check of the provider against the record.

use crate::identity::codes::VOIDED_BEFORE;
use crate::identity::service::{PeopleError, PeopleService};
use crate::identity::telling::{NotTold, observe};
use crate::network::Change;
use ornis_access::{Asked, Difference, ObservedPerson, People, Standing, Subject, differing_groups, differing_people};
use ornis_clock::{Lifetime, Monotonic};
use ornis_identity::{EventKind, ProviderError, Voided};
use ornis_notices::{Cause, Person as Told};
use ornis_schedule::ASK_AGAIN;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// How often the provider is compared with the record (ACS-1.10).
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long the check waits between two persons for each client that it asks about, so that whoever signs in meanwhile does
/// not wait: the provider lets each address make 100 calls in a second.
const CHECK_PAUSE: Duration = Duration::from_millis(40);
/// How far back the log is read again: its instants are of the second, and an entry may be written late.
const OVERLAP: Duration = Duration::from_secs(5);

/// The watch of the people between two looks.
pub struct PeopleWatch {
    service: Arc<PeopleService>,
    monotonic: Arc<dyn Monotonic + Send + Sync>,
    /// Until when the log was read; `None` until every passkey was looked at once.
    read_until: Option<SystemTime>,
    next_check: Option<Lifetime>,
    has_started: bool,
    check_pause: Duration,
}

impl PeopleWatch {
    /// A watch of `service`.
    pub fn new(service: Arc<PeopleService>, monotonic: Arc<dyn Monotonic + Send + Sync>) -> Self {
        Self {
            service,
            monotonic,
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
        // What is found is in the record, which the notices are made from.
        let _passkeys = self.look_at_passkeys();
        let _told = self.tell_everybody();
        let is_due = self
            .next_check
            .is_none_or(|next| next.remaining(self.monotonic.as_ref()).is_none());
        if is_due && let Ok(found) = self.check() {
            changes.extend(found);
            self.next_check = Some(Lifetime::starting_now(self.monotonic.as_ref(), CHECK_EVERY));
        }
        changes.extend(self.asked());
        changes
    }

    /// The notices that the people ask for now, but for what somebody does not want (ADM-1.12).
    fn asked(&self) -> Vec<Change> {
        let people = self.service.people();
        let mut asked = people.asked(self.service.shared.clock.now());
        asked.retain(
            |asked| !matches!(asked, Asked::SecondPasskey(subject) if self.service.is_content_with_one_passkey(subject)),
        );
        notices_of(&people, &asked)
    }

    /// How long until the next look: a minute, or until a code has to be voided, 30 seconds before its end (IDP-8.5).
    pub fn next_look(&self) -> Duration {
        let now = self.service.shared.clock.now();
        let codes = self.service.codes().all();
        let due = codes
            .iter()
            .filter_map(|code| code.expires.checked_sub(VOIDED_BEFORE)?.duration_since(now).ok());
        // One second later, so that it is due then. One that is overdue is tried again at the next look.
        let soonest = due.map(|left| left + Duration::from_secs(1)).min();
        soonest.unwrap_or(ASK_AGAIN).min(ASK_AGAIN)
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
            self.service.finish_registered(&person.subject)?;
            let Some(admission) = &person.admission else { continue };
            // Who is not in its group yet registers through a link: with the link its registration ends, also when only the
            // clock ended it (IDP-8.2). The time of a second passkey ends by itself, and when the clock goes back.
            let is_open = person.standing == Standing::Active && (admission.since..=admission.until).contains(&now);
            let has_link = self.service.links().of(person.subject.as_str()).is_some();
            if !is_open && !has_link {
                self.service.look_at(&person.subject)?;
                self.service.void_codes_of(&person.subject)?;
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
    fn look_at_passkeys(&mut self) -> Result<(), PeopleError> {
        let _turn = self.service.turn();
        let service = &self.service;
        let now = service.shared.clock.now();
        // When the clock went back, the log has instants that are later than now: everybody is looked at.
        let since = self.read_until.filter(|since| *since <= now);
        let subjects: BTreeSet<Subject> = match since {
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
        let mut left = Ok(());
        for subject in subjects {
            // One that is of nobody is found by the check, and one person that fails does not hide the next.
            match service.look_at(&subject) {
                Err(
                    PeopleError::NotAllowed | PeopleError::Refused(_) | PeopleError::Provider(ProviderError::Missing),
                )
                | Ok(_) => {}
                Err(error) => left = Err(error),
            }
        }
        left?;
        let since = since.unwrap_or(now);
        let signed = service.shared.provider.events(EventKind::SignedIn, since)?;
        service.shared.file.change(|people| {
            for event in &signed {
                people.signed_in(&event.subject, event.instant);
            }
        })?;
        self.read_until = Some(now.checked_sub(OVERLAP).unwrap_or(now));
        Ok(())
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
                // One person that the provider refuses does not stop the others: it is a difference from now on.
                Ok(()) | Err(NotTold::Provider(_) | NotTold::Differs) => {}
            }
        }
        Ok(())
    }

    /// Compare everybody and every group with the record (ACS-1.10, IDP-4.8, IDP-4.9). Nothing is changed, but a passkey that
    /// `ornis` does not know is removed (IDP-4.11).
    fn check(&self) -> Result<Vec<Change>, PeopleError> {
        let shared = &self.service.shared;
        let (provider, clients) = (shared.provider.as_ref(), shared.clients.as_ref());
        if !provider.is_closed()? {
            return Err(ProviderError::Unintelligible.into());
        }
        let asked = u32::try_from(clients.identifiers().len()).unwrap_or(u32::MAX);
        let mut observed: Vec<ObservedPerson> = Vec::new();
        for account in provider.accounts()? {
            let subject = account.subject.clone();
            observed.extend(observe((provider, clients), subject.clone(), Some(account))?);
            if self.service.people().person(&subject).is_some() {
                let _turn = self.service.turn();
                self.service.look_at(&subject)?;
            }
            std::thread::sleep(self.check_pause * asked);
        }
        let groups = provider.groups()?;
        // What the people are is read after what the provider said: a change between both is no difference.
        let _turn = self.service.turn();
        let mut people = self.service.people();
        let mut differences = differing_people(&people, (&observed, clients), &[]);
        differences.retain(|difference| match difference {
            Difference::Person(subject, _) => self.differs_still(&people, subject),
            Difference::Group(_) => true,
        });
        let of_people = |people: &mut People| mark(people, &differences);
        self.service.shared.file.change(of_people)?;
        mark(&mut people, &differences);
        differences.extend(differing_groups(&groups, clients));
        let causes: Vec<Cause> = differences
            .iter()
            .map(|difference| cause_of(&people, difference))
            .collect();
        Ok(vec![Change::OnlyRolesOf(causes)])
    }

    /// Look at one person again, because it may have changed while the others were read.
    fn differs_still(&self, people: &People, subject: &Subject) -> bool {
        let shared = &self.service.shared;
        let clients = shared.clients.as_ref();
        match observe((shared.provider.as_ref(), clients), subject.clone(), None) {
            Ok(observed) => {
                let seen: Vec<ObservedPerson> = observed.into_iter().collect();
                let differences = differing_people(people, (&seen, clients), &[]);
                differences
                    .iter()
                    .any(|difference| matches!(difference, Difference::Person(found, _) if found == subject))
            }
            // It was seen different once, and nobody can say now that it is not.
            Err(_) => true,
        }
    }
}

/// Remember who differs in `people`, so that the notice of each lasts for as long as that (ACS-1.10). Whoever is still told
/// something is marked by that.
fn mark(people: &mut People, differences: &[Difference]) {
    let differs = |subject: &Subject| {
        let mut found = differences.iter();
        found.any(|difference| matches!(difference, Difference::Person(other, _) if other == subject))
    };
    let known: Vec<Subject> = people
        .everybody()
        .filter(|person| person.pending.is_none())
        .map(|person| person.subject.clone())
        .collect();
    for subject in known {
        people.differs(&subject, differs(&subject));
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

/// The notices of what `asked` of the `people`, and those that are solved, also of who was removed.
fn notices_of(people: &People, asked: &[Asked]) -> Vec<Change> {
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
        let (absent, waits, differs) = (told.clone(), told.clone(), told.clone());
        changes.extend([
            change(
                person.differs,
                Cause::RolesDiffer {
                    person: differs,
                    name: name.clone(),
                },
            ),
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
