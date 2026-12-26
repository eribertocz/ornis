//! What a person reads when a certificate does not come (`spec/reference/texts.md`).

use ornis_catalog::{ErrorKey, ErrorMessage};
use ornis_certificates::{Address, Invalid};
use ornis_clock::Zone;
use ornis_findings::Code;

/// The text of a certificate for `address` that does not serve for the cause `invalid` (NET-3.6), with its days in
/// `zone`.
pub fn invalid_message(invalid: &Invalid, address: &Address, zone: &Zone) -> ErrorMessage {
    let message = |key| ErrorMessage::new(key, Some(Code::CertificateInvalid.as_str()));
    let day = |instant| zone.local(instant).0.to_string();
    match invalid {
        Invalid::Unreadable => message(ErrorKey::CERTIFICATE_UNREADABLE),
        Invalid::OtherKey => message(ErrorKey::CERTIFICATE_OTHER_KEY),
        Invalid::NameMissing(name) => message(ErrorKey::CERTIFICATE_NAME_MISSING)
            .with("name", name)
            .with("names", address.names().join(", ")),
        Invalid::Dates { not_before, not_after } => message(ErrorKey::CERTIFICATE_DATES)
            .with("start", day(*not_before))
            .with("end", day(*not_after)),
        Invalid::Chain => message(ErrorKey::CERTIFICATE_CHAIN),
    }
}
