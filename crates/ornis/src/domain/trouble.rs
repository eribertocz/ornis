//! Why a certificate of the public authority does not come, and what a person reads then.

use crate::domain::optional_instant;
use crate::domain::texts::invalid_message;
use ornis_acme::AcmeError;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_certificates::{Address, Invalid};
use ornis_clock::Zone;
use ornis_findings::Code;
use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// Why the certificate of a name does not come.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "KeptTrouble", into = "KeptTrouble")]
pub enum Trouble {
    /// The authority.
    Authority(AcmeError),
    /// The DNS server refused the change.
    DnsRefused,
    /// Nobody gave the permission to write in the domain yet.
    NoPermission,
    /// The change did not appear in time: the authority was told nothing (NET-3.7).
    DnsAbsent,
    /// What the authority gave does not serve (NET-3.9, 2).
    Invalid(Invalid),
    /// A program of the installation did not answer, or a file was not written: it is tried again at the next look.
    Here,
}

impl From<AcmeError> for Trouble {
    fn from(error: AcmeError) -> Self {
        Self::Authority(error)
    }
}

impl Trouble {
    /// One word for it, for `orders.json`.
    const fn word(&self) -> &'static str {
        match self {
            Self::Authority(AcmeError::Unreachable) => "acme-unreachable",
            Self::Authority(AcmeError::Refused) => "acme-refused",
            Self::Authority(AcmeError::Gone) => "acme-gone",
            Self::Authority(AcmeError::Terms) => "acme-terms",
            Self::Authority(AcmeError::Limit(_)) => "acme-limit",
            Self::DnsRefused => "dns-refused",
            Self::NoPermission => "dns-permission",
            Self::DnsAbsent => "dns-absent",
            Self::Invalid(invalid) => invalid.word(),
            Self::Here => "here",
        }
    }

    /// Whether the order of the name ended with it.
    pub const fn ends_the_order(&self) -> bool {
        matches!(
            self,
            Self::Authority(AcmeError::Refused | AcmeError::Gone) | Self::Invalid(_)
        )
    }

    /// Whether it says nothing of the order: a person or a program of the installation has to do something first, and the
    /// order goes on as soon as it is done.
    pub const fn waits_for_us(&self) -> bool {
        matches!(
            self,
            Self::Authority(AcmeError::Terms) | Self::NoPermission | Self::Here
        )
    }

    /// The text for the service `name` of `address`, with its times in `zone`; `None` when the services of the
    /// installation say it by themselves.
    pub fn message(&self, name: &str, address: &Address, zone: &Zone) -> Option<ErrorMessage> {
        let message = |key, code: Code| ErrorMessage::new(key, Some(code.as_str()));
        Some(match self {
            Self::Authority(AcmeError::Unreachable) => message(ErrorKey::ACME_UNREACHABLE, Code::AcmeUnreachable),
            Self::Authority(AcmeError::Refused | AcmeError::Gone) => {
                message(ErrorKey::ACME_REFUSED, Code::AcmeRefused).with("name", name)
            }
            Self::Authority(AcmeError::Terms) => message(ErrorKey::ACME_TERMS, Code::AcmeRefused),
            Self::Authority(AcmeError::Limit(until)) => {
                message(ErrorKey::ACME_LIMIT, Code::AcmeLimit).with("time", zone.written(*until))
            }
            Self::DnsRefused | Self::NoPermission => message(ErrorKey::DNS_REFUSED, Code::DnsNotUpdated),
            Self::DnsAbsent => message(ErrorKey::DNS_ABSENT, Code::DnsNotUpdated),
            Self::Invalid(invalid) => invalid_message(invalid, address, zone),
            Self::Here => return None,
        })
    }
}

/// A [`Trouble`] as `orders.json` has it: one word, and what the text for a person needs besides.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptTrouble {
    word: String,
    /// The name that a certificate does not have.
    name: Option<String>,
    /// The first moment of a certificate that is not valid now.
    #[serde(with = "optional_instant")]
    from: Option<SystemTime>,
    /// Its last one, or the end of a limit.
    #[serde(with = "optional_instant")]
    until: Option<SystemTime>,
}

impl From<Trouble> for KeptTrouble {
    fn from(trouble: Trouble) -> Self {
        let word = trouble.word().to_owned();
        let (name, from, until) = match trouble {
            Trouble::Authority(AcmeError::Limit(until)) => (None, None, Some(until)),
            Trouble::Invalid(Invalid::NameMissing(name)) => (Some(name), None, None),
            Trouble::Invalid(Invalid::Dates { not_before, not_after }) => (None, Some(not_before), Some(not_after)),
            _ => (None, None, None),
        };
        Self {
            word,
            name,
            from,
            until,
        }
    }
}

impl TryFrom<KeptTrouble> for Trouble {
    type Error = &'static str;

    fn try_from(kept: KeptTrouble) -> Result<Self, Self::Error> {
        let dates = kept.from.zip(kept.until);
        let mut all = [
            Self::Authority(AcmeError::Unreachable),
            Self::Authority(AcmeError::Refused),
            Self::Authority(AcmeError::Gone),
            Self::Authority(AcmeError::Terms),
            Self::DnsRefused,
            Self::NoPermission,
            Self::DnsAbsent,
            Self::Here,
            Self::Invalid(Invalid::Unreadable),
            Self::Invalid(Invalid::OtherKey),
            Self::Invalid(Invalid::Chain),
        ]
        .into_iter()
        .chain(kept.until.map(|until| Self::Authority(AcmeError::Limit(until))))
        .chain(kept.name.map(|name| Self::Invalid(Invalid::NameMissing(name))))
        .chain(dates.map(|(not_before, not_after)| Self::Invalid(Invalid::Dates { not_before, not_after })));
        all.find(|trouble| trouble.word() == kept.word).ok_or("not a trouble")
    }
}
