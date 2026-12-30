//! The codes of the registry (`spec/reference/codes.md`): the findings of the delivery check
//! (`spec/delivery/check.md`, "Codes") and the errors of the program `ornis`.

use serde::{Serialize, Serializer};

/// A code of the registry (`spec/reference/codes.md`), for example `ORN_DLV_SHEET_MISSING`. The
/// delivery check gives only those of [`Code::ALL`], the program `ornis` those of
/// [`Code::PLATFORM`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Code {
    /// The sheet declares a C6 version this check does not know (DLV-14.3).
    ContractUnknown,
    /// No release sheet among the files (DLV-5.1).
    SheetMissing,
    /// The sheet is not valid JSON, does not match the schema, or breaks a rule of DLV-5 (DLV-5).
    SheetInvalid,
    /// Module or version differ between the sheet, the file names and the signature (DLV-5.3).
    VersionMismatch,
    /// No archive for a required platform (DLV-2.1).
    MissingPlatform,
    /// An archive exceeds a limit of DLV-14.11.
    ArchiveLimit,
    /// A Linux program needs a glibc symbol newer than 2.34 (DLV-2.3).
    GlibcTooNew,
    /// No image for a Linux platform where DLV-2.5 requires one.
    MissingImage,
    /// The program inside the image differs from the archive's (DLV-2.5).
    ImageMismatch,
    /// A file has a reserved ending but not a name of DLV-3 (DLV-3.2, DLV-3.4).
    FileName,
    /// A file listed in the sheet is absent (DLV-5.4).
    FileMissing,
    /// A file of DLV-3.2 or DLV-3.3 is not listed in the sheet (DLV-5.4).
    FileUnlisted,
    /// An archive has an enclosing directory, or lacks the license or notices (DLV-3.5).
    ArchiveLayout,
    /// An archive entry has an absolute path, `..`, or a link outside the archive (DLV-3.5).
    ArchiveUnsafe,
    /// A program of the sheet is absent from an archive (DLV-5.5).
    ProgramMissing,
    /// The checksums file breaks the format (DLV-4.1).
    ChecksumsFormat,
    /// A file's SHA-256 differs from its checksums line or its sheet entry (DLV-4.1, DLV-5.4).
    ChecksumMismatch,
    /// A file has no `.sigstore.json` (DLV-4.2).
    SignatureMissing,
    /// A bundle does not verify, or its subject is not the file (DLV-4.2).
    SignatureInvalid,
    /// A bundle verifies but its identity is not the one `ornis` holds (DLV-4.3).
    SignerUnexpected,
    /// An archive has no bill of materials (DLV-4.5).
    BomMissing,
    /// A bill of materials breaks DLV-4.5.
    BomInvalid,
    /// The check could not be completed (DLV-14.7).
    CheckIncomplete,
    /// `ornis.toml` or an answers file has an unknown key or an invalid value (CFG-1.1).
    ConfigurationInvalid,
    /// Another task holds the lock of the installation (ADM-7.1).
    TaskRunning,
    /// The state folder is missing or cannot be used (PRC-7.6).
    StateUnusable,
    /// A file of the state folder is damaged or of an unknown version (PRC-7.6).
    StateUnknown,
    /// Another `ornis` uses the state folder (PRC-7.6).
    AlreadyRunning,
    /// A service does not start or does not answer (PRC-2.6).
    ServiceDown,
    /// The folder chosen cannot be used for backups or seals (PRC-5.2).
    FolderRefused,
    /// A part of a backup failed its check (BKP-1.6).
    BackupIncomplete,
    /// There is not enough room for a backup or for its test (BKP-1.5, BKP-3.1).
    BackupSpace,
    /// The backup folder cannot be reached (BKP-1.7).
    BackupFolderAbsent,
    /// The key does not open the backup (BKP-5.1).
    BackupKeyWrong,
    /// No time-stamping service answers (BKP-4.2).
    BackupSealsUnreachable,
    /// The backup was made by a row that this `ornis` does not restore (BKP-5.3).
    BackupRowUnknown,
    /// The manifest of a backup is not signed by the key expected (BKP-5.1).
    BackupSignatureInvalid,
    /// The restore test of a backup failed (BKP-3.3).
    BackupTestFailed,
    /// A file to install failed its verification (INS-1.3).
    InstallUnverified,
    /// A folder of the installation was already there and is not of the system (PRC-5.9).
    InstallFolderTaken,
    /// A port of the installation is taken by another program (INS-5.1, INS-5.6).
    PortInUse,
    /// There is not enough free space to install (INS-5.1).
    InstallSpace,
    /// The operating system is older than the reference (INS-5.1).
    SystemVersion,
    /// A name does not resolve to this computer (INS-5.2).
    NameUnresolved,
    /// The network of Windows is public (INS-5.2).
    NetworkPublic,
    /// Another rule of the firewall of the computer refuses the other devices (INS-5.2, NET-1.6).
    FirewallRefuses,
    /// Another device, or another line of the `hosts` file, has a name of the installation (NET-2.2).
    NameTaken,
    /// A certificate could not be renewed (NET-2.7).
    RenewalFailed,
    /// An added range is not a private one (NET-5.1).
    RangePublic,
    /// The public authority did not answer (NET-3.1).
    AcmeUnreachable,
    /// The public authority refused the names or the account (NET-3.1).
    AcmeRefused,
    /// The public authority asks to wait (NET-3.1).
    AcmeLimit,
    /// The challenge record was refused or does not appear (NET-3.2).
    DnsNotUpdated,
    /// The certificate given or received does not serve (NET-3.1, NET-3.6).
    CertificateInvalid,
    /// A role outside the four was asked for (ACS-1.1).
    RoleUnknown,
    /// The change would leave no active administrator (ACS-3.1).
    LastAdministrator,
    /// The action needs a fresh sign-in (ACS-3.5).
    ConfirmationRequired,
    /// The person is not in the group of the administrators (ACS-5.2).
    NotInGroup,
    /// No valid discovery document is at the address (IDP-2.1, IDP-2.3).
    NotOidc,
    /// The issuer of the document is not the address (IDP-2.2).
    IssuerMismatch,
    /// The address of the provider is not `https`, or it is refused (IDP-2.1).
    ProviderAddressRefused,
    /// The test sign-in of a client failed (IDP-7.2).
    ClientFailed,
    /// The one-time link was already used (IDP-8.2).
    LinkUsed,
    /// The one-time link expired, or a newer one voided it (IDP-8.2).
    LinkExpired,
}

impl Code {
    /// Every code of the program `ornis` that is written so far.
    pub const PLATFORM: [Self; 41] = [
        Self::ConfigurationInvalid,
        Self::TaskRunning,
        Self::StateUnusable,
        Self::StateUnknown,
        Self::AlreadyRunning,
        Self::ServiceDown,
        Self::FolderRefused,
        Self::BackupIncomplete,
        Self::BackupSpace,
        Self::BackupFolderAbsent,
        Self::BackupKeyWrong,
        Self::BackupRowUnknown,
        Self::BackupSealsUnreachable,
        Self::BackupSignatureInvalid,
        Self::BackupTestFailed,
        Self::InstallUnverified,
        Self::InstallFolderTaken,
        Self::PortInUse,
        Self::InstallSpace,
        Self::SystemVersion,
        Self::NameUnresolved,
        Self::NetworkPublic,
        Self::FirewallRefuses,
        Self::NameTaken,
        Self::RenewalFailed,
        Self::RangePublic,
        Self::AcmeUnreachable,
        Self::AcmeRefused,
        Self::AcmeLimit,
        Self::DnsNotUpdated,
        Self::CertificateInvalid,
        Self::RoleUnknown,
        Self::LastAdministrator,
        Self::ConfirmationRequired,
        Self::NotInGroup,
        Self::NotOidc,
        Self::IssuerMismatch,
        Self::ProviderAddressRefused,
        Self::ClientFailed,
        Self::LinkUsed,
        Self::LinkExpired,
    ];

    /// Every code of the delivery check, in the order of the table of `spec/delivery/check.md`.
    pub const ALL: [Self; 23] = [
        Self::ContractUnknown,
        Self::SheetMissing,
        Self::SheetInvalid,
        Self::VersionMismatch,
        Self::MissingPlatform,
        Self::ArchiveLimit,
        Self::GlibcTooNew,
        Self::MissingImage,
        Self::ImageMismatch,
        Self::FileName,
        Self::FileMissing,
        Self::FileUnlisted,
        Self::ArchiveLayout,
        Self::ArchiveUnsafe,
        Self::ProgramMissing,
        Self::ChecksumsFormat,
        Self::ChecksumMismatch,
        Self::SignatureMissing,
        Self::SignatureInvalid,
        Self::SignerUnexpected,
        Self::BomMissing,
        Self::BomInvalid,
        Self::CheckIncomplete,
    ];

    /// The code of the registry, for example `ORN_DLV_SHEET_MISSING`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ContractUnknown => "ORN_DLV_CONTRACT_UNKNOWN",
            Self::SheetMissing => "ORN_DLV_SHEET_MISSING",
            Self::SheetInvalid => "ORN_DLV_SHEET_INVALID",
            Self::VersionMismatch => "ORN_DLV_VERSION_MISMATCH",
            Self::MissingPlatform => "ORN_DLV_MISSING_PLATFORM",
            Self::ArchiveLimit => "ORN_DLV_ARCHIVE_LIMIT",
            Self::GlibcTooNew => "ORN_DLV_GLIBC_TOO_NEW",
            Self::MissingImage => "ORN_DLV_MISSING_IMAGE",
            Self::ImageMismatch => "ORN_DLV_IMAGE_MISMATCH",
            Self::FileName => "ORN_DLV_FILE_NAME",
            Self::FileMissing => "ORN_DLV_FILE_MISSING",
            Self::FileUnlisted => "ORN_DLV_FILE_UNLISTED",
            Self::ArchiveLayout => "ORN_DLV_ARCHIVE_LAYOUT",
            Self::ArchiveUnsafe => "ORN_DLV_ARCHIVE_UNSAFE",
            Self::ProgramMissing => "ORN_DLV_PROGRAM_MISSING",
            Self::ChecksumsFormat => "ORN_DLV_CHECKSUMS_FORMAT",
            Self::ChecksumMismatch => "ORN_DLV_CHECKSUM_MISMATCH",
            Self::SignatureMissing => "ORN_DLV_SIGNATURE_MISSING",
            Self::SignatureInvalid => "ORN_DLV_SIGNATURE_INVALID",
            Self::SignerUnexpected => "ORN_DLV_SIGNER_UNEXPECTED",
            Self::BomMissing => "ORN_DLV_BOM_MISSING",
            Self::BomInvalid => "ORN_DLV_BOM_INVALID",
            Self::CheckIncomplete => "ORN_DLV_CHECK_INCOMPLETE",
            Self::ConfigurationInvalid => "ORN_CFG_INVALID",
            Self::TaskRunning => "ORN_ADM_BUSY",
            Self::StateUnusable => "ORN_PRC_STATE_UNUSABLE",
            Self::StateUnknown => "ORN_PRC_STATE_UNKNOWN",
            Self::AlreadyRunning => "ORN_PRC_ALREADY_RUNNING",
            Self::ServiceDown => "ORN_PRC_SERVICE_DOWN",
            Self::FolderRefused => "ORN_PRC_FOLDER_REFUSED",
            Self::NameTaken => "ORN_NET_NAME_TAKEN",
            Self::RenewalFailed => "ORN_NET_RENEWAL_FAILED",
            Self::RangePublic => "ORN_NET_RANGE_PUBLIC",
            Self::AcmeUnreachable => "ORN_NET_ACME_UNREACHABLE",
            Self::AcmeRefused => "ORN_NET_ACME_REFUSED",
            Self::AcmeLimit => "ORN_NET_ACME_LIMIT",
            Self::DnsNotUpdated => "ORN_NET_DNS_NOT_UPDATED",
            Self::CertificateInvalid => "ORN_NET_CERTIFICATE_INVALID",
            _ => self.of_installing(),
        }
    }

    /// The text of a code of installing, and of its checks.
    const fn of_installing(self) -> &'static str {
        match self {
            Self::InstallUnverified => "ORN_INS_UNVERIFIED",
            Self::InstallFolderTaken => "ORN_INS_FOLDER_TAKEN",
            Self::PortInUse => "ORN_INS_PORT_IN_USE",
            Self::InstallSpace => "ORN_INS_SPACE",
            Self::SystemVersion => "ORN_INS_SYSTEM_VERSION",
            Self::NameUnresolved => "ORN_INS_NAME_UNRESOLVED",
            Self::NetworkPublic => "ORN_INS_NETWORK_PUBLIC",
            Self::FirewallRefuses => "ORN_INS_FIREWALL_REFUSES",
            _ => self.of_backups(),
        }
    }

    /// The text of a code of backups.
    const fn of_backups(self) -> &'static str {
        match self {
            Self::BackupIncomplete => "ORN_BKP_INCOMPLETE",
            Self::BackupSpace => "ORN_BKP_SPACE",
            Self::BackupFolderAbsent => "ORN_BKP_FOLDER_ABSENT",
            Self::BackupKeyWrong => "ORN_BKP_KEY_WRONG",
            Self::BackupRowUnknown => "ORN_BKP_ROW_UNKNOWN",
            Self::BackupSealsUnreachable => "ORN_BKP_SEALS_UNREACHABLE",
            Self::BackupSignatureInvalid => "ORN_BKP_SIGNATURE_INVALID",
            Self::BackupTestFailed => "ORN_BKP_TEST_FAILED",
            _ => self.of_people(),
        }
    }

    /// The text of a code of people, roles and the identity provider.
    const fn of_people(self) -> &'static str {
        match self {
            Self::RoleUnknown => "ORN_ACS_ROLE_UNKNOWN",
            Self::LastAdministrator => "ORN_ACS_LAST_ADMINISTRATOR",
            Self::ConfirmationRequired => "ORN_ACS_CONFIRMATION_REQUIRED",
            Self::NotInGroup => "ORN_ACS_NOT_IN_GROUP",
            Self::NotOidc => "ORN_IDP_NOT_OIDC",
            Self::IssuerMismatch => "ORN_IDP_ISSUER_MISMATCH",
            Self::ProviderAddressRefused => "ORN_IDP_ADDRESS_REFUSED",
            Self::ClientFailed => "ORN_IDP_CLIENT_FAILED",
            Self::LinkUsed => "ORN_IDP_LINK_USED",
            Self::LinkExpired => "ORN_IDP_LINK_EXPIRED",
            _ => "",
        }
    }
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::Code;

    #[test]
    fn eng_1_6_every_code_of_the_platform_is_in_the_registry() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/reference/codes.md");
        let registry = std::fs::read_to_string(path).expect("the registry of codes is readable");
        for code in Code::PLATFORM {
            assert!(registry.contains(&format!("| `{}` |", code.as_str())), "{code:?}");
            assert!(!Code::ALL.contains(&code));
        }
    }
}
