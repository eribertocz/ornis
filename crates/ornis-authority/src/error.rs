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
    /// A certificate or a key read back from its file is not one the authority wrote (PRT-3.5).
    Unreadable,
    /// A request to sign is not exactly one for a name, signed with its own key (PRC-5.7).
    RequestRefused,
    /// A root is not one of this installation and nothing more (PRC-5.2, operation 4).
    RootRefused,
    /// This is not a recovery key, or not the one that the root key was sealed to (NET-2.9).
    RecoveryKey,
}

impl fmt::Display for AuthorityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, formatter)
    }
}

impl std::error::Error for AuthorityError {}
