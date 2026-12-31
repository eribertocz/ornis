//! The confirmation of an action by a fresh sign-in (ACS-3.5).

use ornis_findings::Code;
use std::fmt;
use std::time::{Duration, SystemTime};

/// How old the sign-in of a confirmation may be [Default].
pub const FRESH: Duration = Duration::from_secs(300);

/// A token tells its instants to the second.
const SECOND: Duration = Duration::from_secs(1);

/// The actions that are confirmed, each told to the other administrators (ACS-3.7), and that of a second passkey to its person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConfirmedAction {
    /// Name an administrator.
    NameAdministrator,
    /// Lower one.
    LowerAdministrator,
    /// Remove one, or deactivate it.
    RemoveAdministrator,
    /// Change which group maps to a role.
    ChangeMapping,
    /// Change the identity provider.
    ChangeProvider,
    /// Restore a backup.
    Restore,
    /// Delete the archive of a restore.
    DeleteArchive,
    /// Open the installation to other devices (NET-1.6).
    OpenToDevices,
    /// Open the installation to the internet.
    OpenToInternet,
    /// Add an internal range.
    AddRange,
    /// Change or turn off the outside copy of the seals.
    ChangeOutsideCopy,
    /// Change the backup folder.
    ChangeBackupFolder,
    /// Keep fewer backups.
    KeepFewerBackups,
    /// Change the mail server.
    ChangeMailServer,
    /// Turn off the security rows at night.
    TurnOffSecurityAtNight,
    /// Give a new registration link.
    GiveRegistrationLink,
    /// Remove a passkey of an administrator.
    RemovePasskey,
    /// Activate an administrator again.
    ActivateAdministrator,
    /// Make a second passkey of oneself, whatever its role (IDP-4.11).
    AddPasskey,
    /// Rotate the keys.
    RotateKeys,
    /// Uninstall.
    Uninstall,
}

impl ConfirmedAction {
    /// Every one of them.
    pub const ALL: [Self; 21] = [
        Self::NameAdministrator,
        Self::LowerAdministrator,
        Self::RemoveAdministrator,
        Self::ChangeMapping,
        Self::ChangeProvider,
        Self::Restore,
        Self::DeleteArchive,
        Self::OpenToDevices,
        Self::OpenToInternet,
        Self::AddRange,
        Self::ChangeOutsideCopy,
        Self::ChangeBackupFolder,
        Self::KeepFewerBackups,
        Self::ChangeMailServer,
        Self::TurnOffSecurityAtNight,
        Self::GiveRegistrationLink,
        Self::RemovePasskey,
        Self::ActivateAdministrator,
        Self::AddPasskey,
        Self::RotateKeys,
        Self::Uninstall,
    ];
}

/// The action needs a fresh sign-in of the person who asks for it. Nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfirmationRequired;

impl ConfirmationRequired {
    /// Its code.
    pub const fn code(self) -> Code {
        Code::ConfirmationRequired
    }
}

impl fmt::Display for ConfirmationRequired {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the action needs a fresh sign-in")
    }
}

impl std::error::Error for ConfirmationRequired {}

/// Which provider signed the person in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    /// The bundled one, whose `amr` says how the session began.
    Bundled,
    /// That of the company, or of its bridge.
    Company,
}

/// A sign-in, as a token that was verified says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreshSignIn {
    /// The issuer.
    pub issuer: String,
    /// The subject.
    pub subject: String,
    /// `auth_time`; a token without it confirms nothing.
    pub instant: Option<SystemTime>,
    /// `amr`, when the provider emits it.
    pub methods: Option<Vec<String>>,
}

/// The values of `amr` of a passkey or of several factors (RFC 8176, and `phr` and `phrh` of OpenID
/// Connect Extended Authentication Profile).
const STRONG: [&str; 5] = ["phr", "phrh", "hwk", "swk", "mfa"];

/// Whether `sign_in` confirms an action of the person (`issuer`, `subject`) that asked for it at `asked`.
/// A person with a passkey that `ornis` does not know confirms nothing (IDP-4.11).
pub fn confirms(
    provider: Provider,
    sign_in: &FreshSignIn,
    (issuer, subject): (&str, &str),
    asked: SystemTime,
    now: SystemTime,
    has_unknown_passkey: bool,
) -> Result<(), ConfirmationRequired> {
    let is_same = sign_in.issuer == issuer && sign_in.subject == subject;
    let is_fresh = sign_in
        .instant
        .is_some_and(|instant| match now.duration_since(instant) {
            Ok(age) => age <= FRESH,
            // The clock of a company may be a little ahead of this one.
            Err(ahead) => provider == Provider::Company && ahead.duration() <= FRESH,
        });
    let is_strong = match (provider, &sign_in.methods) {
        (Provider::Bundled, methods) => methods.as_deref().is_some_and(|methods| methods == ["phr"]),
        (Provider::Company, None) => true,
        (Provider::Company, Some(methods)) => methods.iter().any(|method| STRONG.contains(&method.as_str())),
    };
    // Both clocks are that of this computer, and the token tells the second.
    let is_later = provider == Provider::Company
        || sign_in
            .instant
            .is_some_and(|instant| asked.duration_since(instant).map_or(true, |before| before < SECOND));
    let confirmed = is_same && is_fresh && is_strong && is_later && !has_unknown_passkey;
    confirmed.then_some(()).ok_or(ConfirmationRequired)
}
