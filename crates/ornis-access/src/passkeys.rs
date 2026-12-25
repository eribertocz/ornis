//! Which passkeys `ornis` knows (IDP-4.11), and what a registration changes (IDP-4.5, ACS-6.4, ACS-6.5).

use crate::people::{People, Refused};
use crate::person::{Admission, KnownPasskey, Pending, Person, Standing, Subject};
use crate::role::ProductRole;
use std::time::{Duration, SystemTime};

/// A passkey as the provider lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedPasskey {
    /// Its identifier in the provider.
    pub identifier: String,
    /// When it was made, to the second.
    pub created: SystemTime,
}

/// What a look at the passkeys of a person found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// The passkey of its link, or of its page of the second one, came: that link is used up.
    pub was_admitted: bool,
    /// How many passkeys were not made from Ornis, or came two for one link: they are removed.
    pub unknown: usize,
}

impl People {
    /// The link of `subject` was used: its passkey may come until `until`, the end of the login code. Who
    /// already exists leaves its group, and what it had open ends (IDP-4.5).
    pub fn open_registration(&mut self, subject: &Subject, now: SystemTime, until: SystemTime) -> Result<(), Refused> {
        let person = self.person_mut(subject)?;
        if person.is_deactivated {
            return Err(Refused::Person);
        }
        if person.standing == Standing::Active {
            person.standing = Standing::Registering;
            person.owes().closes = true;
        }
        person.admission = Some(admission(now, until));
        Ok(())
    }

    /// `subject` asked for another login code with "Try again" (IDP-8.5): its passkey may come until `until`.
    pub fn extend_registration(&mut self, subject: &Subject, until: SystemTime) -> Result<(), Refused> {
        let person = self.person_mut(subject)?;
        let admission = person.admission.as_mut().ok_or(Refused::Person)?;
        admission.until = admission.until.max(until);
        admission.is_over = false;
        Ok(())
    }

    /// `subject`, signed in, asked to register a second passkey: it keeps its group.
    pub fn open_second_passkey(
        &mut self,
        subject: &Subject,
        now: SystemTime,
        until: SystemTime,
    ) -> Result<(), Refused> {
        let person = self.person_mut(subject)?;
        if person.group().is_none() {
            return Err(Refused::Person);
        }
        person.admission = Some(admission(now, until));
        Ok(())
    }

    /// The link of `subject` ended, or its page was left. Without a passkey the sessions that its code
    /// opened end, and who already existed is back in its group only when it still has another passkey (IDP-4.5).
    pub fn close_registration(&mut self, subject: &Subject) {
        let Ok(person) = self.person_mut(subject) else { return };
        let Some(admission) = person.admission.take() else {
            return;
        };
        if admission.passkey.is_none() && person.standing != Standing::Active {
            person.owes().closes = true;
            if person.standing == Standing::Registering && !person.passkeys.is_empty() {
                person.standing = Standing::Active;
            }
        }
    }

    /// End what the login codes opened whose time ended at `now` without a passkey (IDP-4.5). Their links go
    /// on.
    pub fn end_codes(&mut self, now: SystemTime) {
        for person in self
            .people
            .iter_mut()
            .filter(|person| person.standing != Standing::Active)
        {
            let ends = |admission: &&mut Admission| {
                !admission.is_over && admission.passkey.is_none() && admission.until <= now
            };
            let ended = person.admission.as_mut().filter(ends);
            if let Some(admission) = ended {
                admission.is_over = true;
                person.owes().closes = true;
            }
        }
    }

    /// Compare the passkeys of `subject` with those that the provider lists now (IDP-4.11). The one of
    /// its open registration is taken as known; any other that is not known is to be removed at once.
    pub fn passkeys_seen(&mut self, subject: &Subject, observed: &[ObservedPasskey], now: SystemTime) -> Seen {
        let others = self.other_active_administrators(subject);
        let (issuer, readdressed_by) = (self.issuer().to_owned(), self.readdressed_by.clone());
        let Ok(person) = self.person_mut(subject) else {
            return Seen::default();
        };
        // One that the person took away itself does not count any more.
        let is_listed = |passkey: &KnownPasskey| observed.iter().any(|seen| seen.identifier == passkey.identifier);
        person.passkeys.retain(is_listed);
        let is_owed = |pending: &Pending, seen: &ObservedPasskey| pending.passkeys.contains(&seen.identifier);
        let unknown: Vec<&ObservedPasskey> = observed
            .iter()
            .filter(|seen| !person.knows(&seen.identifier))
            .filter(|seen| !person.pending.as_ref().is_some_and(|pending| is_owed(pending, seen)))
            .collect();
        match unknown.as_slice() {
            [] => Seen::default(),
            [one] if admits(person, one) => {
                let keeps = others == 0 || readdressed_by.as_ref() == Some(subject);
                admit(person, &one.identifier, issuer, keeps, now);
                Seen {
                    was_admitted: true,
                    unknown: 0,
                }
            }
            found => Seen {
                was_admitted: false,
                unknown: refuse(person, found),
            },
        }
    }

    fn other_active_administrators(&self, subject: &Subject) -> usize {
        let others = self.people.iter().filter(|person| person.subject != *subject);
        let active = others.filter(|person| person.is_active_administrator(self.issuer()));
        active.count()
    }

    /// Remove the passkey `identifier` of `subject`, which was lost (ACS-6.4). An active administrator is
    /// left (ACS-3.1).
    pub fn remove_passkey(&mut self, subject: &Subject, identifier: &str) -> Result<(), Refused> {
        self.keep_one(|people| {
            let person = people.person_mut(subject)?;
            if !person.knows(identifier) {
                return Err(Refused::Person);
            }
            person.passkeys.retain(|passkey| passkey.identifier != identifier);
            let owed = person.owes();
            owed.passkeys.push(identifier.to_owned());
            owed.renews = true;
            Ok(())
        })
    }
}

const fn admission(since: SystemTime, until: SystemTime) -> Admission {
    Admission {
        since,
        until,
        passkey: None,
        is_over: false,
    }
}

/// Whether the registration of `person` admits `passkey`: only the first one, made while it was open, also
/// when `ornis` sees it later. The provider tells the instant to the second.
fn admits(person: &Person, passkey: &ObservedPasskey) -> bool {
    person.admission.as_ref().is_some_and(|admission| {
        let after = admission
            .since
            .duration_since(passkey.created)
            .map_or(true, |before| before < Duration::from_secs(1));
        admission.passkey.is_none() && after && passkey.created <= admission.until
    })
}

/// Take the passkey of the registration of `person`: it enters its group. An administrator who
/// registered again waits for another one, when there is another active one (ACS-6.5).
fn admit(person: &mut Person, identifier: &str, issuer: String, keeps: bool, now: SystemTime) {
    person.passkeys.push(KnownPasskey {
        identifier: identifier.to_owned(),
        issuer,
    });
    if let Some(admission) = &mut person.admission {
        admission.passkey = Some(identifier.to_owned());
    }
    if person.standing == Standing::Registering && person.role.holds(ProductRole::Administrator) && !keeps {
        person.waits = true;
    }
    if person.standing != Standing::Active {
        person.standing = Standing::Active;
        person.signed_in = Some(now);
        person.owes();
    }
}

/// Remove `found`, and with them the passkey that the same registration already admitted: nobody can say
/// which of the two is of the person. Its link is void.
fn refuse(person: &mut Person, found: &[&ObservedPasskey]) -> usize {
    let mut identifiers: Vec<String> = found.iter().map(|passkey| passkey.identifier.clone()).collect();
    let during = |admission: &Admission| found.iter().any(|passkey| passkey.created <= admission.until);
    let admission = person.admission.take().filter(during);
    if let Some(admitted) = admission.and_then(|admission| admission.passkey) {
        person.passkeys.retain(|passkey| passkey.identifier != admitted);
        if person.passkeys.is_empty() {
            person.standing = Standing::Registering;
        }
        identifiers.push(admitted);
    }
    if person.standing == Standing::Registering && !person.passkeys.is_empty() {
        person.standing = Standing::Active;
    }
    let count = identifiers.len();
    let owed = person.owes();
    owed.passkeys.extend(identifiers);
    owed.renews = true;
    count
}
