//! The failures of the authority.

use std::fmt;

/// Why the authority did not create or issue a certificate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthorityError {
    /// A key could not be generated.
    KeyGeneration,
    /// A certificate could not be built or signed.
    Signing,
    /// A leaf was asked for a name that is not one of NET-4.1 under the installation (NET-2.3).
    NameOutsideInstallation,
    /// A leaf was asked for an IP address (NET-2.3).
    AddressRefused,
    /// The QR code of the root could not be drawn (NET-2.4).
    QrCode,
}

impl fmt::Display for AuthorityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, formatter)
    }
}

impl std::error::Error for AuthorityError {}
