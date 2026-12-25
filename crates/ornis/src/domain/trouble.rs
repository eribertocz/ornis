//! Why a certificate of the public authority does not come, and what a person reads then.

use crate::domain::texts::invalid_message;
use ornis_acme::AcmeError;
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_certificates::{Address, Invalid};
use ornis_clock::Zone;
use ornis_findings::Code;

/// Why the certificate of a name does not come.
#[derive(Clone, Debug, PartialEq, Eq)]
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
