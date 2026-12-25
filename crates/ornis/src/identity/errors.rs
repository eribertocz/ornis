//! The errors of the people and of a provider as a person reads them (EXP-4.1).

use crate::identity::service::PeopleError;
use ornis_access::{NotInGroup, People, Refused, UnknownRole};
use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_findings::Code;
use ornis_identity::{ClientFailed, NotRecognized};
use ornis_one_time_link::LinkError;

fn error(key: ErrorKey, code: Code) -> ErrorMessage {
    ErrorMessage::new(key, Some(code.as_str()))
}

impl PeopleError {
    /// Its text, when it has one of its own.
    pub fn message(&self, people: &People) -> Option<ErrorMessage> {
        let message = match self {
            Self::Refused(Refused::LastAdministrator) => {
                let mut present = people.present();
                let last = present.find(|person| person.is_active_administrator(people.issuer()))?;
                error(ErrorKey::LAST_ADMINISTRATOR, Code::LastAdministrator).with("name", &last.name)
            }
            Self::Confirmation(_) => error(ErrorKey::CONFIRMATION_REQUIRED, Code::ConfirmationRequired),
            Self::Link(LinkError::Used) => error(ErrorKey::LINK_USED, Code::LinkUsed),
            Self::Link(LinkError::Expired | LinkError::Misplaced) => error(ErrorKey::LINK_EXPIRED, Code::LinkExpired),
            _ => return None,
        };
        Some(message)
    }
}

/// The text of a role that does not exist.
pub fn role_unknown(refused: UnknownRole) -> ErrorMessage {
    error(ErrorKey::ROLE_UNKNOWN, refused.code())
}

/// The text of an account that is not in the group of the administrators (ACS-5.2).
pub fn not_in_group(refused: NotInGroup) -> ErrorMessage {
    error(ErrorKey::NOT_IN_GROUP, refused.code())
}

/// The text of a provider that is not used (IDP-2).
pub fn not_recognized(refused: &NotRecognized) -> ErrorMessage {
    match refused {
        NotRecognized::NotOidc => error(ErrorKey::NOT_OIDC, refused.code()),
        NotRecognized::IssuerMismatch(issuer) => {
            error(ErrorKey::ISSUER_MISMATCH, refused.code()).with("issuer", issuer)
        }
        NotRecognized::AddressRefused => error(ErrorKey::ADDRESS_REFUSED, refused.code()),
    }
}

/// The text of the client of `service` whose test sign-in failed (IDP-7.2).
pub fn client_failed(failed: ClientFailed, service: &str) -> ErrorMessage {
    error(ErrorKey::CLIENT_FAILED, failed.code()).with("service", service)
}
