//! The certificates that the services have now, as the updater told them.

use crate::updater_call::Answer;
use ornis_authority::Validity;
use ornis_certificates::fingerprint;
use ornis_clock::{Lifetime, Monotonic};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// The certificate that a service has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Current {
    /// It and its intermediates, in PEM.
    pub chain: String,
    /// Its SHA-256.
    pub fingerprint: String,
    /// From when until when it is valid.
    pub validity: Validity,
}

/// Asks the updater which certificate a service has.
pub type AskInPlace<'watch> = &'watch mut dyn FnMut(&str) -> Option<Answer>;

/// How long an answer is believed: a person or a restored backup may change a certificate behind this program.
const BELIEVED: Duration = Duration::from_secs(60 * 60);

/// The certificate of each name whose service was asked.
#[derive(Default)]
pub struct InUse {
    known: BTreeMap<String, Option<Current>>,
    /// The names that were asked since the hour began.
    fresh: BTreeSet<String>,
    ends: Option<Lifetime>,
}

impl InUse {
    /// Ask for every one again once an hour passed on `monotonic`; until the updater answers, what it told before counts.
    pub fn refresh(&mut self, monotonic: &dyn Monotonic) {
        if self.ends.is_none_or(|ends| ends.remaining(monotonic).is_none()) {
            self.fresh.clear();
            self.ends = Some(Lifetime::starting_now(monotonic, BELIEVED));
        }
    }

    /// Ask for that of the service `owner`, whose name is `name`, when it was not asked in this hour.
    pub fn read(&mut self, owner: &str, name: &str, ask: AskInPlace<'_>) {
        if self.fresh.contains(name) {
            return;
        }
        let Some(there) = ask(owner) else { return };
        let current = there.chain.zip(there.certificate).and_then(|(chain, period)| {
            Some(Current {
                fingerprint: fingerprint(&chain)?,
                chain,
                validity: period.into(),
            })
        });
        self.known.insert(name.to_owned(), current);
        self.fresh.insert(name.to_owned());
    }

    /// Whether it is known which one `name` has, or that it has none.
    pub fn is_known(&self, name: &str) -> bool {
        self.known.contains_key(name)
    }

    /// The one that `name` has.
    pub fn of(&self, name: &str) -> Option<&Current> {
        self.known.get(name)?.as_ref()
    }

    /// Ask again for that of `name`.
    pub fn forget(&mut self, name: &str) {
        self.known.remove(name);
        self.fresh.remove(name);
    }
}
