//! What a person marks "Not wanted" in a notice, and its undo (ADM-1.12).

use super::behind::Behind;
use super::entering::asker_of;
use crate::not_wanted::{Item, Wish};
use aws_lc_rs::digest::{SHA256, digest};
use ornis_access::{Asked, Subject};
use ornis_console::{Call, Person, Refusal};
use ornis_notices::Cause;

/// What the person of `cause` may not want for good.
pub(super) const fn item_of(cause: &Cause) -> Option<Item> {
    match cause {
        Cause::SecondPasskey { .. } => Some(Item::SecondPasskey),
        Cause::SecondAdministrator => Some(Item::SecondAdministrator),
        Cause::OutsideCopy => Some(Item::OutsideCopy),
        _ => None,
    }
}

/// The name of the notice of `item` and `cause`: a digest, that tells nobody whose it is.
pub(super) fn stable_name(item: Item, cause: &Cause) -> String {
    let mut whole = item.as_str().as_bytes().to_vec();
    if let Cause::SecondPasskey { person } = cause {
        for part in [&person.issuer, &person.subject] {
            whole.push(0);
            whole.extend(part.as_bytes());
        }
    }
    let digest = digest(&SHA256, &whole);
    digest
        .as_ref()
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The notice of `item` that `person` sees.
fn cause_of(item: Item, person: &Person) -> Cause {
    match item {
        Item::SecondPasskey => Cause::SecondPasskey {
            person: ornis_notices::Person {
                issuer: person.issuer.clone(),
                subject: person.subject.clone(),
            },
        },
        Item::SecondAdministrator => Cause::SecondAdministrator,
        Item::OutsideCopy => Cause::OutsideCopy,
    }
}

impl Behind {
    /// The item and the notice that `name` names, when the person of `call` sees none because it is not wanted.
    pub(super) fn refused_as(&self, call: &Call, name: &str) -> Option<(Item, Cause)> {
        let items = [Item::SecondPasskey, Item::SecondAdministrator, Item::OutsideCopy];
        let mut items = items.into_iter().map(|item| (item, cause_of(item, &call.person)));
        items.find(|(item, cause)| stable_name(*item, cause) == name && self.is_refused(&call.person, *item))
    }

    fn is_refused(&self, person: &Person, item: Item) -> bool {
        let subject = Subject::try_from(person.subject.clone());
        let people = self.entrance.people();
        match item {
            Item::SecondPasskey => people
                .zip(subject.ok())
                .is_some_and(|(people, subject)| people.is_content_with_one_passkey(&subject)),
            Item::SecondAdministrator => people.is_some_and(|people| people.people().wants_one_administrator()),
            Item::OutsideCopy => self.seals.as_ref().is_some_and(|seals| seals.wishes.unwanted.is_so()),
        }
    }

    /// Whether `item` is still something to recommend to `person`.
    pub(super) fn is_asked(&self, person: &Person, item: Item) -> bool {
        let Some(people) = self.entrance.people() else {
            return item == Item::OutsideCopy;
        };
        let asked = people.people().asked(self.doors.clock.now());
        asked.iter().any(|asked| match (item, asked) {
            (Item::SecondPasskey, Asked::SecondPasskey(subject)) => subject.as_str() == person.subject,
            (Item::SecondAdministrator, Asked::SecondAdministrator) => true,
            _ => false,
        }) || item == Item::OutsideCopy
    }

    /// Keep `wish` of the person of `call`.
    pub(super) fn wish(&self, call: &Call, item: Item, wish: Wish) -> Result<(), Refusal> {
        if item == Item::OutsideCopy {
            let seals = self.seals.as_ref().ok_or(Refusal::absent())?;
            // No task that writes the configuration too is between the reading and the writing of it.
            let _alone = self.alone()?;
            let kept = seals.wishes.keep(&Self::actor(&call.person), wish);
            return kept.map_err(|_| Refusal::failed());
        }
        let (people, asker) = (
            self.entrance.people().ok_or(Refusal::absent())?,
            asker_of(&call.person)?,
        );
        let kept = match item {
            Item::SecondPasskey => people.wish_for_passkeys(&asker, wish),
            _ => people.wish_for_administrators(&asker, wish),
        };
        kept.map_err(|error| self.refusal_of(&error))
    }
}
