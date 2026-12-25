//! The certificates that the services have now, as the updater told them.

use crate::updater_call::Answer;
use ornis_authority::Validity;
use ornis_certificates::fingerprint;
use std::collections::BTreeMap;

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

/// The certificate of each name whose service was asked.
#[derive(Default)]
pub struct InUse(BTreeMap<String, Option<Current>>);

impl InUse {
    /// Ask for that of the service `owner`, whose name is `name`, when it is not known.
    pub fn read(&mut self, owner: &str, name: &str, ask: AskInPlace<'_>) {
        if self.is_known(name) {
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
        self.0.insert(name.to_owned(), current);
    }

    /// Whether it is known which one `name` has, or that it has none.
    pub fn is_known(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// The one that `name` has.
    pub fn of(&self, name: &str) -> Option<&Current> {
        self.0.get(name)?.as_ref()
    }

    /// Ask again for that of `name`.
    pub fn forget(&mut self, name: &str) {
        self.0.remove(name);
    }
}
