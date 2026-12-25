//! What is left of each order between two starts (PRC-7.13): `orders.json`, in the state folder.

use crate::domain::optional_instant;
use crate::domain::trouble::Trouble;
use ornis_acme::{AcmeError, LONGEST_WAIT};
use ornis_durable::{Disk, DocumentError, FileName, Version, read_document, replace_document};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

/// The file of the orders.
pub const ORDERS_FILE: &str = "orders.json";

/// How long until a failed order is tried again the first time, and at most (NET-3.9, 4).
const FIRST_RETRY: Duration = Duration::from_secs(60 * 60);
const LONGEST_RETRY: Duration = Duration::from_secs(24 * 60 * 60);
/// The least that is waited, whatever the authority says.
const SHORTEST_WAIT: Duration = Duration::from_secs(60);

/// The window that the authority gave for a certificate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptWindow {
    /// Its first moment.
    #[serde(with = "ornis_clock::instant")]
    pub start: SystemTime,
    /// Its last one.
    #[serde(with = "ornis_clock::instant")]
    pub end: SystemTime,
}

/// The renewal of a certificate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Renewal {
    /// The SHA-256 of the certificate: it is of no other.
    pub certificate: String,
    /// The window, when the authority gave one.
    pub window: Option<KeptWindow>,
    /// The instant at which it is renewed.
    #[serde(with = "ornis_clock::instant")]
    pub at: SystemTime,
    /// When the window is asked again.
    #[serde(with = "ornis_clock::instant")]
    pub ask_again: SystemTime,
}

/// What is kept of one name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The address of its open order.
    pub order: Option<String>,
    /// The value of its challenge, until it is deleted from the domain.
    pub value: Option<String>,
    /// When its certificate is renewed.
    pub renewal: Option<Renewal>,
    /// How many times in a row its order failed.
    pub failures: u32,
    /// Why, the last time.
    pub cause: Option<Trouble>,
    /// Nothing is asked for it before this instant, which `ornis` chose.
    #[serde(with = "optional_instant")]
    pub not_before: Option<SystemTime>,
    /// Nor before this one, which the authority said: a person does not shorten it.
    #[serde(with = "optional_instant")]
    pub limited_until: Option<SystemTime>,
    /// Whether its service may not know yet that it has a new certificate: it is told again after a cut (DLV-6.6).
    pub is_new: bool,
    /// The end of the certificate that its service shows until it takes the new one, when it has any.
    #[serde(with = "optional_instant")]
    pub replaced: Option<SystemTime>,
}

/// Whether `instant` is still to come at `now`. One that is further away than `longest`, the most that anybody could have
/// said, is that of a clock that was wrong.
fn is_ahead(instant: Option<SystemTime>, longest: Duration, now: SystemTime) -> bool {
    instant.is_some_and(|instant| now < instant && instant <= now + longest)
}

impl Entry {
    /// Whether something may be asked for it at `now`.
    pub fn may_ask(&self, now: SystemTime) -> bool {
        !is_ahead(self.not_before, LONGEST_RETRY, now) && self.limit(now).is_none()
    }

    /// Until when the authority said to wait, when that is after `now`.
    pub fn limit(&self, now: SystemTime) -> Option<SystemTime> {
        self.limited_until
            .filter(|_| is_ahead(self.limited_until, LONGEST_WAIT, now))
    }

    /// Why its new certificate does not come, at `now` and when it needs one: until when the authority said to wait, or
    /// what its last order had. The day after a certificate is none.
    pub fn cause(&self, now: SystemTime) -> Option<Trouble> {
        let limit = self.limit(now).map(|until| AcmeError::Limit(until).into());
        limit.or_else(|| self.cause.clone())
    }

    /// Its order failed at `now` because of `cause`: after 1 hour, and then after twice the time before, at most once a
    /// day.
    pub fn failed(&mut self, now: SystemTime, cause: Trouble) {
        self.failures = self.failures.saturating_add(1);
        let doubled = 2u32.saturating_pow(self.failures - 1);
        self.not_before = Some(now + FIRST_RETRY.saturating_mul(doubled).min(LONGEST_RETRY));
        self.cause = Some(cause);
    }

    /// The authority asked at `now` to wait until `until`.
    pub fn limited(&mut self, now: SystemTime, until: SystemTime) {
        let before = self.limit(now).unwrap_or(now);
        self.limited_until = Some(until.max(now + SHORTEST_WAIT).max(before));
    }

    /// The certificate that ends at `end` is about to be replaced. While a service may still show an older one, the end of
    /// that one counts.
    pub const fn replaces(&mut self, end: Option<SystemTime>) {
        if !self.is_new {
            self.replaced = end;
        }
    }

    /// Its certificate came at `now`. Whatever window the authority gives for it, no other is asked for
    /// a day.
    pub fn succeeded(&mut self, now: SystemTime) {
        *self = Self {
            value: self.value.take(),
            not_before: Some(now + LONGEST_RETRY),
            limited_until: self.limited_until,
            is_new: true,
            replaced: self.replaced,
            ..Self::default()
        };
    }

    /// A person asks to try now: what the authority said stays.
    pub const fn again(&mut self) {
        self.not_before = None;
    }
}

/// The document of the orders, by the name of each service in the domain.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Orders {
    version: Version<1>,
    names: BTreeMap<String, Entry>,
}

fn file() -> Result<FileName, DocumentError> {
    FileName::new(ORDERS_FILE).ok_or(DocumentError::Format)
}

impl Orders {
    /// Those that the state folder has.
    pub fn read(state: &dyn Disk) -> Result<Self, DocumentError> {
        Ok(read_document(state, &file()?)?.unwrap_or_default())
    }

    /// Keep them in the state folder.
    pub fn keep(&self, state: &dyn Disk) -> Result<(), DocumentError> {
        replace_document(state, &file()?, self)
    }

    /// Keep them when they are not those that the disk has, `kept`.
    pub fn keep_changes(&self, kept: &mut Self, state: &dyn Disk) -> Result<(), DocumentError> {
        if self != kept {
            self.keep(state)?;
            kept.clone_from(self);
        }
        Ok(())
    }

    /// What is kept of `name`.
    pub fn of(&self, name: &str) -> Entry {
        self.names.get(name).cloned().unwrap_or_default()
    }

    /// What is kept of `name`, to change it.
    pub fn of_mut(&mut self, name: &str) -> &mut Entry {
        self.names.entry(name.to_owned()).or_default()
    }

    /// What is kept of every name.
    pub fn all_mut(&mut self) -> impl Iterator<Item = (&str, &mut Entry)> {
        self.names.iter_mut().map(|(name, entry)| (name.as_str(), entry))
    }

    /// Keep what there is of `names`, each with an entry, so that what the authority says to all of them reaches it. The
    /// others are of an address of before.
    pub fn keep_only(&mut self, names: &[String]) {
        self.names.retain(|name, _| names.contains(name));
        for name in names {
            self.names.entry(name.clone()).or_default();
        }
    }
}
